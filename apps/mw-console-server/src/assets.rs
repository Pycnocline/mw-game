pub(crate) fn asset(path: &str) -> Option<(&'static str, &'static str)> {
    Some(match path {
        "/" | "/index.html" => ("text/html", include_str!("../../../web/gateway.html")),
        "/gateway.js" => ("text/javascript", include_str!("../../../web/gateway.js")),
        "/map.js" => ("text/javascript", include_str!("../../../web/map.js")),
        "/map-tiles.js" => ("text/javascript", include_str!("../../../web/map-tiles.js")),
        "/views.js" => ("text/javascript", include_str!("../../../web/views.js")),
        "/format.js" => ("text/javascript", include_str!("../../../web/format.js")),
        "/style.css" => ("text/css", include_str!("../../../web/style.css")),
        "/console.css" => ("text/css", include_str!("../../../web/console.css")),
        _ => return None,
    })
}
