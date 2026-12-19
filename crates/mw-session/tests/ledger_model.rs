//! 逐步对照完整回执列表。每次从列表重算用量和淘汰对象，不保留任何增量索引。
use mw_session::{Admit, Digest, LedgerConfig, OpId, OpTable, PlayerId, ReceiptLedger};
use std::sync::Arc;

const RANK: [u8; 3] = [0, 0, 1];
const WINDOW: [usize; 3] = [3, 4, 7];
// 1 和 2 对应内容相同但独立分配的回复。只有同一编号的非空回复共享计费。
const SIZE: [usize; 5] = [0, 12, 12, 31, 67];
const PLAYERS: usize = 64;

#[derive(Clone, Copy, Debug)]
struct Row {
    table: usize,
    player: usize,
    op: u64,
    head: usize,
    body: usize,
}

impl Row {
    fn header(self) -> Vec<u8> {
        vec![(self.op + self.player as u64 + self.table as u64) as u8; self.head]
    }
}

struct Model {
    cfg: LedgerConfig,
    order: [usize; 3],
    retired: [[u64; 3]; PLAYERS],
    rows: Vec<Row>,
}

impl Model {
    fn usage(&self) -> (usize, [usize; PLAYERS]) {
        let mut total = 0;
        let mut per_player = [0; PLAYERS];
        let mut seen = [false; SIZE.len()];
        for r in &self.rows {
            let private = r.head + self.cfg.entry_overhead;
            per_player[r.player] += private + SIZE[r.body];
            total += private;
            if !seen[r.body] {
                total += SIZE[r.body];
                seen[r.body] = true;
            }
        }
        (total, per_player)
    }

    fn retire(&mut self, p: usize, t: usize, op: u64) {
        self.retired[p][t] = self.retired[p][t].max(op);
        self.rows
            .retain(|r| r.player != p || r.table != t || r.op > op);
    }

    fn commit(&mut self, row: Row) {
        let (p, t) = (row.player, row.table);
        if row.op <= self.retired[p][t] {
            return;
        }
        let bytes = row.head + self.cfg.entry_overhead + SIZE[row.body];
        if bytes > self.cfg.per_player || bytes > self.cfg.total {
            self.retire(p, t, row.op);
            return;
        }
        self.rows.push(row);
        let window = self.rows.iter().filter(|r| r.player == p && r.table == t);
        if window.clone().count() > WINDOW[t] {
            let first = window.map(|r| r.op).min().unwrap();
            self.retire(p, t, first);
        }
        loop {
            let (total, usage) = self.usage();
            let victim = if usage[p] > self.cfg.per_player {
                p
            } else if total > self.cfg.total {
                let max = usage.iter().max().unwrap();
                // 顺序扫描，遇到占用并列优先选择编号最小的玩家。
                usage.iter().position(|n| n == max).unwrap()
            } else {
                break;
            };
            let first = self
                .rows
                .iter()
                .filter(|r| r.player == victim)
                .min_by_key(|r| (RANK[r.table], r.op, self.order[r.table]))
                .unwrap();
            self.retire(victim, first.table, first.op);
        }
    }

    fn check(&self, ledger: &ReceiptLedger, tables: &mut [OpTable; 3], step: usize) {
        let (total, usage) = self.usage();
        assert_eq!(ledger.total_bytes(), total, "step {step}");
        assert_eq!(
            ledger.stats().max_player_bytes,
            *usage.iter().max().unwrap()
        );
        for (p, bytes) in usage.iter().enumerate() {
            let player = PlayerId(p as u64);
            assert_eq!(
                ledger.player_bytes(player),
                *bytes,
                "step {step}, {player:?}"
            );
            for (t, table) in tables.iter_mut().enumerate() {
                let retired = self.retired[p][t];
                let floor = OpId(retired + 1);
                assert_eq!(
                    table.floor(player),
                    floor,
                    "step {step}, {player:?}, table {t}"
                );
                if retired != 0 {
                    assert_eq!(
                        table.admit(player, OpId(retired), Digest(retired)),
                        Admit::Stale { floor }
                    );
                }
            }
        }
        for &r in &self.rows {
            let p = PlayerId(r.player as u64);
            let Admit::Replay(receipt) = tables[r.table].admit(p, OpId(r.op), Digest(r.op)) else {
                panic!("step {step}, lost {r:?}");
            };
            assert_eq!(receipt.head(), r.header());
            assert_eq!(receipt.body().as_ref(), vec![9; SIZE[r.body]]);
        }
    }
}

fn draw(seed: &mut u64, bound: usize) -> usize {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed % bound as u64) as usize
}

fn run(players: usize, per_player: usize, total: usize) {
    let cfg = LedgerConfig {
        per_player,
        total,
        entry_overhead: 4,
    };
    let ledger = ReceiptLedger::new(cfg);
    let new_table = |t: usize| OpTable::with_ledger(WINDOW[t], ledger.clone(), RANK[t]);
    let mut tables = std::array::from_fn(new_table);
    let mut model = Model {
        cfg,
        order: [0, 1, 2],
        retired: [[0; 3]; PLAYERS],
        rows: Vec::new(),
    };
    let bodies = SIZE.map(|n| Arc::<[u8]>::from(vec![9; n]));
    let mut next = [[0u64; 3]; PLAYERS];
    let mut seed = 0x518e_1098_4242_3741;
    for step in 0..1200 {
        // 首轮按编号倒序等额入账，大规模组的最后一个玩家触发并列淘汰。
        let (p, t, action) = if step < players {
            (players - step - 1, 2, 3)
        } else {
            (
                draw(&mut seed, players),
                draw(&mut seed, 3),
                draw(&mut seed, 31),
            )
        };
        let player = PlayerId(p as u64);
        let n = next[p][t];
        match action {
            0 => {
                tables[t] = new_table(t);
                model.order[t] = step + 3;
                model.rows.retain(|r| r.table != t);
                for retired in &mut model.retired {
                    retired[t] = 0;
                }
                for cursor in &mut next {
                    cursor[t] = 0;
                }
            }
            1..=2 => {
                let up_to = n.saturating_sub(draw(&mut seed, 4) as u64);
                tables[t].ack(player, OpId(up_to));
                model.retire(p, t, up_to);
            }
            _ => {
                // 同一张表内允许多笔在途。逆序完成时，较早的请求可能已经退役。
                let count = if action >= 25 { 2 } else { 1 };
                next[p][t] += count;
                for op in n + 1..=n + count {
                    assert_eq!(tables[t].admit(player, OpId(op), Digest(op)), Admit::New);
                }
                for op in (n + 1..=n + count).rev() {
                    let (head, body) = if step < players {
                        (16, 0)
                    } else if action == 4 {
                        (per_player + 1, 0)
                    } else {
                        (draw(&mut seed, 17), draw(&mut seed, SIZE.len()))
                    };
                    let row = Row {
                        table: t,
                        player: p,
                        op,
                        head,
                        body,
                    };
                    if body == 0 {
                        tables[t].commit(player, OpId(op), row.header()).unwrap();
                    } else {
                        tables[t]
                            .commit_shared(player, OpId(op), row.header(), bodies[body].clone())
                            .unwrap();
                    }
                    model.commit(row);
                    model.check(&ledger, &mut tables, step);
                }
                continue;
            }
        }
        model.check(&ledger, &mut tables, step);
    }
    drop(tables);
    assert_eq!(ledger.total_bytes(), 0);
}

#[test]
fn mixed_receipts_match_a_full_scan_after_every_change() {
    run(PLAYERS, 137, (PLAYERS - 1) * 20);
    run(4, 128, 320);
    run(3, 1000, 4096);
    run(5, 96, 54);
}

#[test]
fn maximum_configured_charge_does_not_wrap_before_eviction() {
    for limit in [1, 2] {
        let ledger = ReceiptLedger::new(LedgerConfig {
            per_player: usize::MAX,
            total: usize::MAX,
            entry_overhead: usize::MAX,
        });
        let mut table = OpTable::with_ledger(16, ledger.clone(), 0);
        for n in 1..=2 {
            let p = PlayerId(n.min(limit));
            assert_eq!(table.admit(p, OpId(n), Digest(n)), Admit::New);
            table.commit(p, OpId(n), vec![]).unwrap();
            assert_eq!(ledger.total_bytes(), usize::MAX);
            assert_eq!(ledger.stats().max_player_bytes, usize::MAX);
        }
        assert_eq!(table.floor(PlayerId(1)), OpId(2));
        assert!(matches!(
            table.admit(PlayerId(limit), OpId(2), Digest(2)),
            Admit::Replay(_)
        ));
        drop(table);
        assert_eq!(ledger.total_bytes(), 0);
    }
}
