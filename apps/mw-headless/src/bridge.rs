//! 目录通道给外部消费者投递，提交后才确认。网页读取已提交的年表，不能代替宿主确认。
mod console;
pub(crate) use console::serve;

use mw_mod_chronicle::{ChronicleSnapshot, Delivery, CHRONICLE_ID};
use mw_runtime::{CommandError, RawCmd, World};
use std::fs;
use std::io::Write;
use std::path::Path;

/// 单条年表投递在操作号碰撞时的最大确认重试次数。
const MAX_ACK_ATTEMPTS: usize = 64;

pub(crate) fn deliver(world: &mut World, dir: &Path) -> Result<(), String> {
    let (_, snapshot) = world
        .snapshot::<ChronicleSnapshot>()
        .ok_or("年表模块未启用")?;
    let batch: Vec<_> = snapshot.pending_deliveries().cloned().collect();
    for message in batch {
        publish(dir, &message)
            .map_err(|e| format!("投递 {}-{} 失败，{e}", message.base, message.seq))?;
        ack_delivery(world, message.base, message.seq, MAX_ACK_ATTEMPTS)?;
    }
    Ok(())
}

fn ack_delivery(world: &mut World, base: u32, seq: u64, max_attempts: usize) -> Result<(), String> {
    let revision = world.revision(CHRONICLE_ID).ok_or("年表模块未启用")?;
    let mut op = u64::MAX - revision;
    for _ in 0..max_attempts {
        let ack = RawCmd {
            player: 0,
            op,
            target: CHRONICLE_ID.into(),
            expected_revision: revision,
            payload: format!("ack {base} {seq}").into_bytes(),
        };
        match world.submit(ack) {
            Ok(receipt) if receipt.revision > revision => return Ok(()),
            Ok(_) | Err(CommandError::Conflict) => {
                op = op.checked_sub(1).ok_or("服务端操作号已用尽")?
            }
            Err(e) => return Err(format!("年表投递确认失败，{e:?}")),
        }
    }
    Err(format!(
        "年表投递确认 {base}-{seq} 超过最大重试次数 {max_attempts}"
    ))
}

fn publish(dir: &Path, message: &Delivery) -> std::io::Result<()> {
    publish_with(dir, message, |a, b| fs::hard_link(a, b))
}

fn publish_with(
    dir: &Path,
    message: &Delivery,
    link: impl FnOnce(&Path, &Path) -> std::io::Result<()>,
) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let name = format!("{}-{}.json", message.base, message.seq);
    let dst = dir.join(&name);
    // 尝试次数随重试变化，不能进入持久身份或正文。
    let data = serde_json::to_vec(&serde_json::json!({
        "base":message.base,"seq":message.seq.to_string(),"text":message.text,
    }))?;
    let validate = || -> std::io::Result<()> {
        if !dst.symlink_metadata()?.file_type().is_file() || fs::read(&dst)? != data {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "同一投递号已存在不同内容",
            ));
        }
        Ok(())
    };
    if dst.try_exists()? {
        validate()?;
    } else {
        let tmp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
        let mut file = fs::File::create_new(&tmp)?;
        let result = (|| {
            file.write_all(&data)?;
            file.sync_all()?;
            drop(file);
            // 硬链接只会创建新文件。并发重试不能覆盖先前已经提交的正文。
            match link(&tmp, &dst) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => validate(),
                Err(e) if e.kind() == std::io::ErrorKind::Unsupported => Err(std::io::Error::new(
                    e.kind(),
                    format!("投递目录所在文件系统不支持硬链接，无法安全防覆盖提交：{e}"),
                )),
                Err(e) => Err(e),
            }
        })();
        let _ = fs::remove_file(&tmp);
        result?;
    }
    #[cfg(unix)]
    fs::File::open(dir)?.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_mod_chronicle::ChronicleModule;
    use mw_runtime::{ModuleSet, WorldConfig};

    fn world_with_delivery() -> World {
        let mut world = ModuleSet::new()
            .add(ChronicleModule)
            .build(WorldConfig::default())
            .unwrap();
        for (op, payload) in [(1, "base 1 workshop 7"), (2, "notify 1 1 lost 1")] {
            world
                .submit(RawCmd {
                    player: 0,
                    op,
                    target: CHRONICLE_ID.into(),
                    expected_revision: op - 1,
                    payload: payload.as_bytes().to_vec(),
                })
                .unwrap();
        }
        world.advance(3_000).unwrap();
        world
    }

    #[test]
    fn unsupported_hard_link_explains_reason_and_cleans_tmp() {
        let dir = std::env::temp_dir().join(format!("mw-bridge-hl-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let msg = Delivery {
            base: 1,
            seq: 1,
            text: "lost 1".into(),
            attempt: 0,
        };
        let err = publish_with(&dir, &msg, |_, _| {
            Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
        })
        .unwrap_err();
        assert!(err.to_string().contains("不支持硬链接"), "{err}");
        assert!(!dir.join("1-1.json").exists());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ack_delivery_bounds_retry_loop_on_op_collisions() {
        let mut world = world_with_delivery();
        let rev = world.revision(CHRONICLE_ID).unwrap();
        let after_rev = rev + 2;
        // 占掉 ack_delivery 将要尝试的前两个候选操作号，验证超过上限后返回错误而非死循环。
        for delta in 0..2 {
            world
                .submit(RawCmd {
                    player: 0,
                    op: u64::MAX - after_rev - delta,
                    target: CHRONICLE_ID.into(),
                    expected_revision: rev + delta,
                    payload: b"stock 1 base:wire 1".to_vec(),
                })
                .unwrap();
        }
        let err = ack_delivery(&mut world, 1, 1, 2).unwrap_err();
        assert!(err.contains("超过最大重试次数"), "{err}");
        // 给足重试次数时跳过碰撞操作号并成功确认。
        ack_delivery(&mut world, 1, 1, 4).unwrap();
        let (_, snap) = world.snapshot::<ChronicleSnapshot>().unwrap();
        assert_eq!(snap.pending_deliveries().count(), 0);
    }
}
