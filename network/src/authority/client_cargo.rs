//! 客户端的在途货查询（`MWG1`），与机器窗口查询分文件以控制规模。

use super::cargo_query::{read_marks, request_bytes};
use super::client::LiveClient;
use crate::{limits::REQUEST_DEADLINE, Mode};
use anyhow::{Context, Result};
use mw_factory_host::{CargoMark, FaceMark};
use tokio::time::timeout;

impl LiveClient {
    /// 取回中心方块坐标附近管里在途货的画面位置，以及改过进出面的机器。
    /// 服务端只回自己授权区块里的内容。
    pub async fn fetch_pipe_cargo(
        &self,
        mode: Mode,
        center: [i32; 3],
    ) -> Result<(Vec<CargoMark>, Vec<FaceMark>)> {
        let req = request_bytes(&self.ticket, center);
        let (_, mut reply) = self.session.request(mode, &req).await?;
        timeout(REQUEST_DEADLINE, read_marks(&mut reply))
            .await
            .context("cargo request timed out")?
    }
}
