//! 动光标上那一堆的操作。

use super::*;

pub(super) fn take_cursor(
    reg: &ItemRegistry,
    core: &mut PlayerCore,
    key: &ResKey,
    count: u32,
) -> Result<(), Reject> {
    let kind = resolve(reg, key, count)?;
    let cursor = &mut core.active_mut().cursor;
    match cursor.0 {
        Some(s) if s.same_kind(&kind) && s.count >= count => {
            cursor.0 = (s.count > count).then(|| s.with_count(s.count - count));
            Ok(())
        }
        _ => Err(Reject::Missing),
    }
}

pub(super) fn set_cursor(
    reg: &ItemRegistry,
    core: &mut PlayerCore,
    from: &Option<(ResKey, u32)>,
    to: &Option<(ResKey, u32)>,
) -> Result<(), Reject> {
    let now = core.active().cursor.0.map(|s| (res_key(reg, s), s.count));
    if &now != from {
        return Err(Reject::Conflict);
    }
    let next = match to {
        Some((key, n)) => {
            let stack = resolve(reg, key, *n)?;
            if *n > reg.max_stack(stack.item) {
                return Err(Reject::Invalid("光标堆超过堆叠上限"));
            }
            Some(stack)
        }
        None => None,
    };
    core.active_mut().cursor.0 = next;
    Ok(())
}
