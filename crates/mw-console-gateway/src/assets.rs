/// The rehearsal module is a build product (`tools/build_rehearsal.py`), too
/// large to compile into every host, so it is read from `MW_REHEARSAL_WASM` or
/// `rehearsal.wasm` next to the executable.
pub(crate) fn rehearsal_wasm() -> Option<Vec<u8>> {
    let path = std::env::var_os("MW_REHEARSAL_WASM")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            Some(
                std::env::current_exe()
                    .ok()?
                    .parent()?
                    .join("rehearsal.wasm"),
            )
        })?;
    std::fs::read(path).ok()
}

pub(crate) fn asset(path: &str) -> Option<(&'static str, &'static str)> {
    Some(match path {
        "/" | "/index.html" => ("text/html", include_str!("../../../web/gateway.html")),
        "/gateway.js" => ("text/javascript", include_str!("../../../web/gateway.js")),
        "/commands.js" => ("text/javascript", include_str!("../../../web/commands.js")),
        "/vault.js" => ("text/javascript", include_str!("../../../web/vault.js")),
        "/intents.js" => ("text/javascript", include_str!("../../../web/intents.js")),
        "/rehearsal.js" => ("text/javascript", include_str!("../../../web/rehearsal.js")),
        "/rehearsal-worker.js" => (
            "text/javascript",
            include_str!("../../../web/rehearsal-worker.js"),
        ),
        "/sw.js" => ("text/javascript", include_str!("../../../web/sw.js")),
        "/map.js" => ("text/javascript", include_str!("../../../web/map.js")),
        "/map-tiles.js" => ("text/javascript", include_str!("../../../web/map-tiles.js")),
        "/camera.js" => ("text/javascript", include_str!("../../../web/camera.js")),
        "/camera-frame.js" => (
            "text/javascript",
            include_str!("../../../web/camera-frame.js"),
        ),
        "/camera-alerts.js" => (
            "text/javascript",
            include_str!("../../../web/camera-alerts.js"),
        ),
        "/camera-gl.js" => ("text/javascript", include_str!("../../../web/camera-gl.js")),
        "/camera-atlas.json" => (
            "application/json",
            include_str!("../../../web/camera-atlas.json"),
        ),
        "/views.js" => ("text/javascript", include_str!("../../../web/views.js")),
        "/format.js" => ("text/javascript", include_str!("../../../web/format.js")),
        "/style.css" => ("text/css", include_str!("../../../web/style.css")),
        "/console.css" => ("text/css", include_str!("../../../web/console.css")),
        _ => return None,
    })
}

/// The block atlas of the camera page, the only binary asset.
pub(crate) const CAMERA_ATLAS: &[u8] = include_bytes!("../../../web/camera-atlas.png");
