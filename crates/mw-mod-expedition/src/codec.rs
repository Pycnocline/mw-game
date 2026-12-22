//! 站点私有状态的小端编码。

use mw_expedition::rules::{Ledger, Requirement};

pub(crate) fn take<'a>(b: &mut &'a [u8], n: usize) -> Result<&'a [u8], String> {
    let (head, rest) = b.split_at_checked(n).ok_or("站点存档过短")?;
    *b = rest;
    Ok(head)
}

pub(crate) fn flag(b: &mut &[u8]) -> Result<bool, String> {
    match take(b, 1)?[0] {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err("站点标志无效".into()),
    }
}

pub(crate) fn number(b: &mut &[u8]) -> Result<u32, String> {
    let bytes = take(b, 4)?.try_into().map_err(|_| "站点存档过短")?;
    Ok(u32::from_le_bytes(bytes))
}

pub(crate) fn put_ledger(out: &mut Vec<u8>, ledger: &Ledger) {
    for d in ledger.delivered() {
        out.extend(d.to_le_bytes());
    }
}

pub(crate) fn ledger(b: &mut &[u8], needs: &'static [Requirement]) -> Result<Ledger, String> {
    let delivered = needs
        .iter()
        .map(|_| number(b))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Ledger::restore(needs, &delivered)?)
}
