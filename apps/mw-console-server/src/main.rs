//! Standalone gateway: `mw-console-server --account 1 --views web/mock/views.json`.
use mw_console_gateway::{
    serve_with, CameraHub, DemoCamera, DemoMap, FileSource, Gateway, MapService, ServeConfig,
    Services,
};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    if let Err(e) = run() {
        eprintln!("mw-console-server: {e}");
        std::process::exit(2);
    }
}

fn run() -> Result<(), String> {
    let (mut port, mut bind, mut account, mut views, mut state, mut demo_map, mut demo_camera) = (
        8088u16,
        IpAddr::V4(Ipv4Addr::LOCALHOST),
        0u64,
        None,
        None,
        false,
        false,
    );
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut next = || args.next().ok_or(format!("{a} 需要一个值"));
        match a.as_str() {
            "--port" => port = next()?.parse().map_err(|_| "端口无效")?,
            "--bind" => bind = next()?.parse().map_err(|_| "地址无效")?,
            "--account" => account = next()?.parse().map_err(|_| "账户编号无效")?,
            "--views" => views = Some(next()?),
            "--state" => state = Some(next()?.into()),
            "--demo-map" => demo_map = true,
            "--demo-camera" => demo_camera = true,
            _ => {
                return Err(format!(
                    "未知参数 {a}；可用：--port --bind --account --views --state --demo-map --demo-camera"
                ))
            }
        }
    }
    let views = views.ok_or("缺少 --views 视图文件（样例见 web/mock/views.json）")?;
    let gateway = Arc::new(Gateway::open(state)?);
    if account != 0 {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        let code = gateway
            .issue_code(account, now)
            .map_err(|e| format!("{e:?}"))?;
        eprintln!("配对码（5 分钟内有效，只能用一次）：{code}");
    }
    let listener = TcpListener::bind(SocketAddr::new(bind, port)).map_err(|e| e.to_string())?;
    eprintln!(
        "gateway=http://{}/",
        listener.local_addr().map_err(|e| e.to_string())?
    );
    if !bind.is_loopback() {
        eprintln!("警告：非回环地址只有明文 HTTP，请放在带 TLS 的反向代理后面。");
    }
    let map = demo_map.then(|| Arc::new(MapService::new(Arc::new(DemoMap), 8)));
    let cameras = demo_camera.then(|| {
        let hub = Arc::new(CameraHub::new(Arc::new(DemoCamera)));
        DemoCamera::run(hub.clone());
        hub
    });
    let services = Arc::new(Services {
        orders: None,
        view: Arc::new(FileSource::new(views)),
        map,
        commands: None,
        cameras,
    });
    serve_with(listener, gateway, services, ServeConfig::default()).map_err(|e| e.to_string())
}
