//! 变化通知（`MWW1`）：客户端报上自己已知的状态，服务端扣住请求，等有不一样的才回。
//!
//! 请求带已知的背包修订、死亡序号、体征指纹、聊天序号和场景游标。模拟线程每推进一拍、每执行
//! 一条命令后比一次，有变化立即回；[`HOLD`] 内没有变化就回空的，客户端接着再问。回复只说哪几类
//! 变了、哪些区块变了，内容由客户端用原有的查询去取，所以漏掉一次通知也不会丢状态。
//!
//! 每名玩家同一时刻只留最新的一个请求。

use super::dispatch::SimRequest;
use super::service::AuthorityService;
use super::state::AuthorityState;
use anyhow::{anyhow, Context, Result};
use mw_session::{digest, PlayerId};
use mw_world::ChunkPos;
use mw_worldgen::dimension::DimensionId;
use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::oneshot;

mod client;
mod wire;
pub use wire::{News, Seen};

pub(crate) const NEWS_REQUEST: &[u8; 4] = b"MWW1";
/// 没有变化时最多扣住多久。要短于服务端处理请求的期限，关服时也不用等太久。
const HOLD: Duration = Duration::from_secs(2);
/// 记住最近这么多次区块变化。更早的由客户端的轮流复查补上。
const LOG: usize = 4096;
/// 一次最多报这么多个区块，剩下的下一次接着报。
const MAX_CHUNKS: usize = 64;

pub(super) struct Watch {
    ticket: [u8; 32],
    seen: Seen,
    reply: oneshot::Sender<Result<News>>,
}

struct Change {
    dim: DimensionId,
    pos: ChunkPos,
    /// 变完之后的场景修订。
    revision: u64,
}

/// 等着的请求与最近变过的区块。
#[derive(Default)]
pub(super) struct NewsHost {
    waiting: BTreeMap<PlayerId, Watch>,
    /// 从 1 起递增的变化序号，和它说的那次变化。
    log: VecDeque<(u64, Change)>,
    last: u64,
}

impl NewsHost {
    /// 记下某维度里刚变过的区块和它们的新修订。
    pub(super) fn note(
        &mut self,
        dim: &DimensionId,
        revision: u64,
        chunks: impl Iterator<Item = ChunkPos>,
    ) {
        for pos in chunks {
            self.last += 1;
            let change = Change {
                dim: dim.clone(),
                pos,
                revision,
            };
            self.log.push_back((self.last, change));
        }
        let extra = self.log.len().saturating_sub(LOG);
        self.log.drain(..extra);
    }

    /// 游标，恒不为 0。
    fn cursor(&self) -> u64 {
        self.last + 1
    }
}

/// 体征文本的指纹，两边用同一种算法。
pub(super) fn fingerprint(text: &str) -> u64 {
    digest(text.as_bytes()).0
}

impl Watch {
    /// 登记。已经有不一样的马上回，否则留下等。
    pub(super) fn register(self, st: &mut AuthorityState) {
        let Some((player, _)) = st.grants.authorize_any(&self.ticket) else {
            let _ = self.reply.send(Err(anyhow!("news access denied")));
            return;
        };
        let now = st.started.elapsed().as_millis() as u64;
        st.active_players.insert(player, now);
        if let Err(e) = st.ensure_player(player, &self.ticket, now) {
            let _ = self.reply.send(Err(e));
            return;
        }
        if let Some(old) = st.news.waiting.insert(player, self) {
            let scenes = old.seen.scenes;
            let _ = old.reply.send(Ok(News::none(scenes)));
        }
        tell(st, player);
    }
}

/// 一拍或一条命令之后：看看谁等的东西变了。
pub(super) fn tell_all(st: &mut AuthorityState) {
    let players: Vec<_> = st.news.waiting.keys().copied().collect();
    for player in players {
        tell(st, player);
    }
}

fn tell(st: &mut AuthorityState, player: PlayerId) {
    let Some(watch) = st.news.waiting.remove(&player) else {
        return;
    };
    if watch.reply.is_closed() {
        return;
    }
    if st.grants.authorize_any(&watch.ticket).is_none() {
        let _ = watch.reply.send(Err(anyhow!("news access denied")));
        return;
    }
    let news = compare(st, player, &watch);
    if news.is_empty() && watch.seen.scenes != 0 {
        let seen = Seen {
            scenes: news.scenes,
            ..watch.seen
        };
        st.news.waiting.insert(player, Watch { seen, ..watch });
    } else {
        let _ = watch.reply.send(Ok(news));
    }
}

fn compare(st: &mut AuthorityState, player: PlayerId, watch: &Watch) -> News {
    let seen = &watch.seen;
    let (chunks, scenes) = changed_chunks(st, player, watch);
    let inventory = st.players.state.core(player.0).is_some_and(|core| {
        let creative = core.mode == mw_mod_player::Mode::Creative;
        seen.inventory != Some((st.players.state.rev(player.0), creative))
    });
    let died = super::death_query::answer(st, player, seen.death).seq > seen.death;
    let status = fingerprint(&super::death_query::status(st, player));
    News {
        inventory,
        life: died || status != seen.status,
        chat: st.chat.has_since(player, seen.chat),
        scenes,
        chunks,
    }
}

/// 游标之后变过、在玩家视距内且有权看的区块与各自最新的修订，和新的游标。
fn changed_chunks(
    st: &mut AuthorityState,
    player: PlayerId,
    watch: &Watch,
) -> (Vec<(ChunkPos, u64)>, u64) {
    let (from, end) = (watch.seen.scenes, st.news.cursor());
    // 第一次问，或游标来自上一次开服：从现在算起。
    if from == 0 || from >= end {
        return (Vec::new(), end);
    }
    let dim = super::dim_route::issuer_dim(st, &watch.ticket);
    let Ok(Some(feet)) = st.in_dim(&dim, |st| st.player_position(player)) else {
        return (Vec::new(), end);
    };
    let center = super::presence::chunk_of(feet);
    let [h, v] = st.grants.view_radius().map(|r| i64::from(r) + 1);
    let near = |a, b, r| (i64::from(a) - i64::from(b)).abs() <= r;
    let first = st.news.log.partition_point(|(seq, _)| *seq < from);
    let mut found = BTreeMap::new();
    for (seq, change) in st.news.log.range(first..) {
        let pos = change.pos;
        let shown = change.dim == dim
            && near(pos.x, center.x, h)
            && near(pos.z, center.z, h)
            && near(pos.y, center.y, v)
            && st.grants.authorize(&watch.ticket, pos).is_some();
        if !shown {
            continue;
        }
        if found.len() == MAX_CHUNKS && !found.contains_key(&pos) {
            return (found.into_iter().collect(), *seq);
        }
        found.insert(pos, change.revision);
    }
    (found.into_iter().collect(), end)
}

impl AuthorityService {
    pub(crate) async fn respond_news(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let seen = Seen::read_from(reader).await?;
        self.check_player_access(&ticket)?;
        let scenes = seen.scenes;
        let (reply, rx) = oneshot::channel();
        self.queue.request(SimRequest::Watch(Watch {
            ticket,
            seen,
            reply,
        }))?;
        let news = match tokio::time::timeout(HOLD, rx).await {
            Ok(news) => news.context("authority stopped")??,
            Err(_) => News::none(scenes),
        };
        Ok(news.encode())
    }
}

#[cfg(test)]
mod tests;
