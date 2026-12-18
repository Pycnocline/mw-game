use serde::{de::DeserializeOwned, Serialize};
pub trait WearState: Serialize + DeserializeOwned + Sized {
    fn valid(&self) -> bool {
        true
    }
    fn encode(&self) -> Vec<u8> {
        let mut bytes = vec![1];
        serde_json::to_writer(&mut bytes, self).expect("integer wear data");
        bytes
    }
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let Some((&1, data)) = bytes.split_first() else {
            return Err("存档版本不匹配".into());
        };
        let state: Self = serde_json::from_slice(data).map_err(|e| e.to_string())?;
        if !state.valid() {
            return Err("装备数据无效".into());
        }
        Ok(state)
    }
}
