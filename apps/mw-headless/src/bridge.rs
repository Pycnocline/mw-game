//! 目录通道给外部消费者投递，提交后才确认。网页读取已提交的年表，不能代替宿主确认。
mod console;
pub(crate) use console::serve;

use mw_mod_chronicle::{ChronicleSnapshot, Delivery, CHRONICLE_ID};
use mw_runtime::{CommandError, RawCmd, World};
use std::fs;
use std::io::Write;
use std::path::Path;

pub(crate) fn deliver(world: &mut World, dir: &Path) -> Result<(), String> {
    let (_, snapshot) = world
        .snapshot::<ChronicleSnapshot>()
        .ok_or("年表模块未启用")?;
    let batch: Vec<_> = snapshot.pending_deliveries().cloned().collect();
    for message in batch {
        publish(dir, &message)
            .map_err(|e| format!("投递 {}-{} 失败，{e}", message.base, message.seq))?;
        let revision = world.revision(CHRONICLE_ID).ok_or("年表模块未启用")?;
        let mut op = u64::MAX - revision;
        loop {
            let ack = RawCmd {
                player: 0,
                op,
                target: CHRONICLE_ID.into(),
                expected_revision: revision,
                payload: format!("ack {} {}", message.base, message.seq).into_bytes(),
            };
            match world.submit(ack) {
                Ok(receipt) if receipt.revision > revision => break,
                Ok(_) | Err(CommandError::Conflict) => {
                    op = op.checked_sub(1).ok_or("服务端操作号已用尽")?
                }
                Err(e) => return Err(format!("年表投递确认失败，{e:?}")),
            }
        }
    }
    Ok(())
}

fn publish(dir: &Path, message: &Delivery) -> std::io::Result<()> {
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
            match fs::hard_link(&tmp, &dst) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => validate(),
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
