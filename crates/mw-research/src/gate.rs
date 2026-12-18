#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Need {
    pub process: Option<String>,
    pub device_tier: u8,
    pub supply_tier: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub processes: Vec<String>,
    pub tier: u8,
    pub accepts_up_to: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Face {
    pub supply_tier: Option<u8>,
    pub power_ok: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Ok,
    DeviceMissing,
    SupplyTierLow,
    Overvoltage,
    PowerShort,
}

/// Evaluate one input face. The cable limits available power but does not
/// change the tier the source presents at the face.
pub fn judge(need: &Need, device: &Device, face: &Face) -> Verdict {
    if device.tier < need.device_tier
        || need
            .process
            .as_ref()
            .is_some_and(|p| !device.processes.contains(p))
    {
        return Verdict::DeviceMissing;
    }
    match face.supply_tier {
        None => Verdict::SupplyTierLow,
        Some(tier) if tier < need.supply_tier => Verdict::SupplyTierLow,
        Some(tier) if tier > device.accepts_up_to => Verdict::Overvoltage,
        _ if !face.power_ok => Verdict::PowerShort,
        _ => Verdict::Ok,
    }
}
