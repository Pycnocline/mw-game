"""全部登记的包：目录、直接依赖、测试依赖和文档欠账。每个包一行，按包名排序。

只按真实包名匹配，别名不改变依赖方向。检查逻辑在 check_structure.py。
"""

from crate_rules import CRATES
from wiring_rules import WIRING

# 应用与客户端：目录、运行时直接依赖。
APPS = {
    "mw-android": ("client/android", {"jni", "mw-desktop", "tar", "winit"}),
    "mw-audio": ("client/audio", set()),
    "mw-audio-out": ("client/audio-out", {"mw-audio", "rodio"}),
    "mw-autoplay": ("client/autoplay", {"glam", "mw-items", "mw-play", "mw-player", "mw-stream", "mw-world"}),
    "mw-chat": ("client/chat", {"mw-core"}),
    "mw-console-server": ("apps/mw-console-server", {"mw-console-gateway"}),
    "mw-demo": ("apps/mw-demo", {"mw-machine", "serde", "serde_json"}),
    "mw-desktop": ("client/desktop", {
        "egui", "egui-winit", "gilrs", "glam", "mw-audio", "mw-audio-out", "mw-chat", "mw-command",
        "mw-console-gateway", "mw-crashdump", "mw-crew", "mw-graphics", "mw-horizon", "mw-hudlayout", "mw-items",
        "mw-keymap", "mw-lab", "mw-lab-occlusion", "mw-lab-radiance",
        "mw-machine-ui", "mw-map", "mw-map-world", "mw-mod-claims", "mw-mod-waypoints", "mw-net", "mw-play",
        "mw-player", "mw-program", "mw-runtime", "mw-save", "mw-scene", "mw-stream", "mw-telemetry", "mw-trials",
        "mw-ui", "mw-uipaint",
        "mw-world", "serde_json", "winit",
    }),
    "mw-graphics": ("client/graphics", {
        "ash", "bytemuck", "egui", "egui-wgpu", "glam", "libloading", "mw-scene", "objc2", "objc2-foundation",
        "objc2-metal", "mw-trace", "png", "pollster", "wgpu", "wgpu-ffx",
    }),
    "mw-horizon": ("client/horizon", {"bytemuck", "glam", "mw-graphics", "wgpu"}),
    "mw-hudlayout": ("client/hudlayout", set()),
    "mw-inspector": ("client/inspector", {
        "egui", "egui-winit", "glam", "mw-graphics", "mw-scene", "mw-telemetry", "mw-trace-model",
        "serde_json", "winit",
    }),
    "mw-lab-occlusion": ("client/lab/occlusion", {"bytemuck", "mw-graphics", "wgpu"}),
    "mw-lab-radiance": ("client/lab/radiance", {"bytemuck", "glam", "mw-graphics", "wgpu"}),
    "mw-mcp": ("apps/mw-mcp", {"mw-telemetry", "serde_json"}),
    "mw-net": ("client/net", {"mw-network", "mw-session", "mw-world", "tokio"}),
    "mw-rehearsal-web": ("apps/mw-rehearsal-web", {"mw-rehearsal", "serde_json"}),
    "mw-scene": ("client", {"glam", "mw-machine", "mw-player", "mw-world", "serde", "serde_json"}),
    "mw-seed-preview": ("apps/mw-seed-preview", {"mw-map", "mw-map-world", "mw-maptile", "mw-world", "mw-worldgen"}),
    "mw-showcase": ("client/showcase", {
        "glam", "mw-fluidfield", "mw-items", "mw-play", "mw-player", "mw-runtime", "mw-scene", "mw-stream",
        "mw-world", "mw-worldgen",
    }),
    "mw-simulator": ("apps/mw-simulator", {"mw-core", "mw-industry", "serde", "serde_json"}),
    "mw-space-mesh": ("client/space-mesh", {"glam", "mw-ring", "mw-scene", "mw-space-store", "mw-world"}),
    "mw-stream": ("client/stream", {"mw-scene", "mw-trace", "mw-world"}),
    "mw-trials": ("client/trials", {
        "glam", "mw-items", "mw-play", "mw-player", "mw-runtime", "mw-scene", "mw-showcase", "mw-stream", "mw-voyage",
        "mw-world", "mw-worldgen",
    }),
    "mw-uipaint": ("client/uipaint", {"egui", "mw-items", "mw-keymap", "mw-ui", "png"}),
    "mw-wiki": ("apps/mw-wiki", {"mw-items", "mw-packs", "mw-runtime", "mw-sandbox", "serde_json"}),
}
PACKAGES = CRATES | WIRING | APPS

# 只允许出现在开发依赖里的边。
TEST_ONLY = {
    "mw-android": {"tempfile"},
    "mw-desktop": {"mw-network", "mw-rehearsal", "mw-space-store", "pollster", "tempfile", "tokio", "wgpu"},
    "mw-endgame": {"mw-content", "serde_json"},
    "mw-factory-host": {"mw-content"},
    "mw-headless": {"mw-circuit", "mw-factory-host", "mw-logistics", "mw-signal", "mw-zone"},
    "mw-machine": {"mw-industry"},
    "mw-machine-ui": {"mw-power", "mw-sandbox"},
    "mw-magic": {"mw-content", "serde_json"},
    "mw-migrate": {"mw-world"},
    "mw-horizon": {"egui", "mw-scene", "png"},
    "mw-mod-worldext": {"serde_json"},
    "mw-voyage": {"mw-world"},
    "mw-net": {"glam", "mw-items", "mw-play", "mw-player", "mw-save", "mw-scene", "mw-stream", "tempfile"},
    "mw-packs": {"mw-vehicle-plan"},
    "mw-pathfind": {"mw-logistics"},
    "mw-player": {"mw-ring", "mw-space"},
    "mw-player-db": {"mw-items", "mw-session", "mw-world"},
    "mw-player-store": {"mw-world"},
    "mw-power": {"mw-content"},
    "mw-reactor": {"mw-content"},
    "mw-rehearsal": {"mw-logistics", "mw-mod-structure"},
    "mw-ruins": {"serde_json"},
    "mw-sandbox": {"serde_json"},
    "mw-save": {"mw-worldgen"},
    "mw-showcase": {"mw-trace-model"},
    "mw-space-mesh": {"egui", "mw-graphics"},
    "mw-stream": {"mw-worldgen"},
    "mw-structure": {"mw-content"},
    "mw-thermal": {"mw-content"},
    "mw-trials": {"mw-player"},
    "mw-ui": {"mw-sandbox"},
    "mw-uipaint": {"mw-sandbox"},
    "mw-vault-host": {"mw-content", "mw-factory-host", "mw-mod-logistics", "mw-mod-structure", "mw-power", "mw-worldgen", "serde_json"},
}

CLIENT_RUNTIME = {
    "mw-android",
    "mw-autoplay",
    "mw-desktop",
    "mw-graphics",
    "mw-horizon",
    "mw-inspector",
    "mw-lab-occlusion",
    "mw-lab-radiance",
    "mw-net",
    "mw-play",
    "mw-showcase",
    "mw-space-mesh",
    "mw-stream",
    "mw-trials",
    "mw-uipaint",
}
CLIENT_ONLY = CLIENT_RUNTIME | {"mw-scene"}

# 文档欠账清单。名单内的包暂时允许 #![allow(missing_docs)]，补完改为 warn 并删除。名单外不得绕过检查。见 Issue 556。
DOC_DEBT = {
    "mw-bench", "mw-chronicle", "mw-claims", "mw-combat", "mw-content", "mw-core", "mw-crops",
    "mw-culture", "mw-diet", "mw-economy", "mw-endgame", "mw-endgame-grid", "mw-expedition",
    "mw-fluidfield", "mw-gates", "mw-gear", "mw-genome", "mw-gridstore", "mw-husbandry", "mw-industry",
    "mw-items", "mw-logistics", "mw-machine", "mw-machine-ui", "mw-magic", "mw-migrate", "mw-oredist",
    "mw-pathfind", "mw-power", "mw-power-opt", "mw-reactor", "mw-rites", "mw-ruins", "mw-save",
    "mw-session", "mw-steward", "mw-structure", "mw-survey", "mw-telemetry", "mw-thermal", "mw-ui",
    "mw-vault", "mw-vault-site", "mw-wear", "mw-wire", "mw-world", "mw-worldgen",
}
