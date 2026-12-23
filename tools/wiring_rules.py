"""接线模块及宿主的直接依赖白名单。分层方向仍由底座规则检查。"""

WIRING = {
    "mw-actions": ("crates/mw-actions", {
        "glam", "mw-enchant", "mw-items", "mw-mod-containers", "mw-mod-diet", "mw-mod-drops",
        "mw-mod-environment", "mw-mod-factory", "mw-mod-player", "mw-mod-terrain", "mw-mod-vitals",
        "mw-player", "mw-runtime", "mw-sandbox", "mw-world",
    }),
    "mw-mod-automation": ("crates/mw-mod-automation", {
        "mw-pathfind", "mw-runtime", "mw-steward",
    }),
    "mw-mod-blocks": ("crates/mw-mod-blocks", {
        "mw-items", "mw-runtime", "mw-world",
    }),
    "mw-mod-chronicle": ("crates/mw-mod-chronicle", {
        "mw-bridge", "mw-chronicle", "mw-runtime",
    }),
    "mw-mod-claims": ("crates/mw-mod-claims", {
        "mw-claims", "mw-runtime", "mw-world",
    }),
    "mw-mod-combat": ("crates/mw-mod-combat", {
        "mw-behavior", "mw-combat", "mw-runtime",
    }),
    "mw-mod-culture": ("crates/mw-mod-culture", {
        "mw-culture", "mw-genome", "mw-husbandry", "mw-individual", "mw-runtime",
    }),
    "mw-mod-containers": ("crates/mw-mod-containers", {
        "mw-items", "mw-logistics", "mw-runtime",
    }),
    "mw-mod-expedition": ("crates/mw-mod-expedition", {
        "mw-expedition", "mw-runtime",
    }),
    "mw-mod-diet": ("crates/mw-mod-diet", {
        "mw-diet", "mw-runtime",
    }),
    "mw-mod-drops": ("crates/mw-mod-drops", {
        "mw-drops", "mw-items", "mw-runtime",
    }),
    "mw-mod-actors": ("crates/mw-mod-actors", {
        "mw-runtime",
    }),
    "mw-mod-player": ("crates/mw-mod-player", {
        "mw-items", "mw-runtime",
    }),
    "mw-mod-environment": ("crates/mw-mod-environment", {
        "mw-runtime", "mw-world",
    }),
    "mw-mod-terrain": ("crates/mw-mod-terrain", {
        "mw-runtime", "mw-sandbox", "mw-world",
    }),
    "mw-mod-vitals": ("crates/mw-mod-vitals", {
        "mw-runtime", "mw-vitals",
    }),
    "mw-mod-blast": ("crates/mw-mod-blast", {
        "mw-runtime", "mw-world",
    }),
    "mw-mod-physics": ("crates/mw-mod-physics", {
        "mw-runtime", "mw-world",
    }),
    "mw-mod-economy": ("crates/mw-mod-economy", {
        "mw-economy", "mw-runtime",
    }),
    "mw-mod-endgame": ("crates/mw-mod-endgame", {
        "mw-endgame", "mw-endgame-grid", "mw-power", "mw-runtime",
    }),
    "mw-mod-endgame-site": ("crates/mw-mod-endgame-site", {
        "mw-endgame", "mw-endgame-grid", "mw-machine", "mw-oredist", "mw-power", "mw-runtime", "mw-structure", "mw-world",
    }),
    "mw-mod-factory": ("crates/mw-mod-factory", {
        "mw-runtime",
    }),
    "mw-mod-farm": ("crates/mw-mod-farm", {
        "mw-crops", "mw-genome", "mw-runtime", "mw-world", "mw-worldgen",
    }),
    "mw-mod-fluidfield": ("crates/mw-mod-fluidfield", {
        "mw-fluidfield", "mw-machine", "mw-runtime", "mw-world",
        "mw-worldgen",
    }),
    "mw-mod-gates": ("crates/mw-mod-gates", {
        "mw-gates", "mw-runtime",
    }),
    "mw-mod-gear": ("crates/mw-mod-gear", {
        "mw-gear", "mw-runtime", "mw-wear",
    }),
    "mw-mod-gridstore": ("crates/mw-mod-gridstore", {
        "mw-gridstore", "mw-runtime",
    }),
    "mw-mod-husbandry": ("crates/mw-mod-husbandry", {
        "mw-crops", "mw-genome", "mw-husbandry", "mw-individual", "mw-items", "mw-runtime", "mw-world",
    }),
    "mw-mod-logistics": ("crates/mw-mod-logistics", {
        "mw-logistics", "mw-machine", "mw-pathfind", "mw-power", "mw-runtime",
        "mw-world",
    }),
    "mw-mod-machine": ("crates/mw-mod-machine", {
        "mw-content", "mw-items", "mw-machine", "mw-plant-parts", "mw-power",
        "mw-power-opt", "mw-runtime", "mw-structure", "mw-world",
    }),
    "mw-mod-magic": ("crates/mw-mod-magic", {
        "mw-gear", "mw-magic", "mw-rites", "mw-runtime",
    }),
    "mw-mod-plant": ("crates/mw-mod-plant", {
        "mw-enclosure", "mw-machine", "mw-plant-hall", "mw-plant-line", "mw-plant-parts", "mw-power", "mw-runtime", "mw-world",
    }),
    "mw-mod-powerplant": ("crates/mw-mod-powerplant", {
        "mw-machine", "mw-power", "mw-runtime", "mw-reactor", "mw-structure", "mw-thermal", "mw-world",
    }),
    "mw-mod-power": ("crates/mw-mod-power", {
        "mw-content", "mw-items", "mw-machine", "mw-power",
        "mw-power-opt", "mw-runtime", "mw-world",
    }),
    "mw-mod-seaport": ("crates/mw-mod-seaport", {"mw-runtime", "mw-sea-lane", "mw-world"}),
    "mw-mod-storage": ("crates/mw-mod-storage", {
        "mw-gridstore", "mw-machine", "mw-power", "mw-runtime", "mw-structure", "mw-world",
    }),
    "mw-mod-reactor": ("crates/mw-mod-reactor", {
        "mw-reactor", "mw-runtime",
    }),
    "mw-mod-research": ("crates/mw-mod-research", {
        "mw-research", "mw-runtime",
    }),
    "mw-mod-settle": ("crates/mw-mod-settle", {
        "mw-runtime", "mw-settle",
    }),
    "mw-mod-structure": ("crates/mw-mod-structure", {
        "mw-content", "mw-runtime", "mw-structure", "mw-world",
    }),
    "mw-mod-survey": ("crates/mw-mod-survey", {
        "mw-runtime", "mw-survey",
    }),
    "mw-mod-thermal": ("crates/mw-mod-thermal", {
        "mw-runtime", "mw-thermal",
    }),
    "mw-mod-vault": ("crates/mw-mod-vault", {
        "mw-runtime", "mw-vault", "mw-vault-site", "mw-zone", "mw-world",
    }),
    "mw-mod-camera": ("crates/mw-mod-camera", {
        "mw-runtime",
    }),
    "mw-mod-waypoints": ("crates/mw-mod-waypoints", {
        "mw-items", "mw-runtime",
    }),
    "mw-mod-worldext": ("crates/mw-mod-worldext", {
        "mw-machine", "mw-oredist", "mw-ruins", "mw-runtime", "mw-vault", "mw-world",
        "mw-worldgen",
    }),
    "mw-headless": ("apps/mw-headless", {
        "mw-bench", "mw-content", "mw-fluidfield", "mw-machine", "mw-packs", "mw-mod-automation",
        "mw-mod-chronicle", "mw-mod-claims", "mw-mod-combat", "mw-mod-culture",
        "mw-mod-diet", "mw-mod-drops", "mw-mod-economy", "mw-mod-endgame",
        "mw-mod-farm", "mw-mod-fluidfield", "mw-mod-gates", "mw-mod-gear",
        "mw-mod-gridstore", "mw-mod-husbandry", "mw-mod-logistics", "mw-mod-machine",
        "mw-mod-magic", "mw-mod-power", "mw-mod-reactor", "mw-mod-research",
        "mw-mod-settle", "mw-mod-structure", "mw-mod-survey", "mw-mod-thermal",
        "mw-mod-vault", "mw-mod-waypoints", "mw-mod-worldext", "mw-power", "mw-runtime",
        "mw-migrate", "mw-save", "mw-survey", "mw-telemetry", "mw-crashdump", "mw-world",
        "mw-worldgen",
        "rayon", "serde_json",
    }),
    "mw-packs": ("crates/mw-packs", {
        "mw-command", "mw-construct", "mw-content", "mw-crew", "mw-items", "mw-machine", "mw-magic", "mw-vault",
        "mw-mod-endgame-site", "mw-mod-automation", "mw-mod-blocks", "mw-mod-camera", "mw-mod-chronicle", "mw-mod-claims", "mw-mod-combat", "mw-mod-culture", "mw-mod-diet", "mw-mod-drops", "mw-mod-economy", "mw-mod-endgame", "mw-mod-expedition", "mw-expedition", "mw-mod-farm", "mw-mod-fluidfield", "mw-mod-gates", "mw-mod-gear", "mw-mod-gridstore", "mw-mod-husbandry", "mw-mod-logistics", "mw-mod-machine", "mw-mod-magic", "mw-mod-plant", "mw-mod-power", "mw-mod-powerplant", "mw-mod-reactor", "mw-mod-research", "mw-mod-seaport", "mw-mod-settle", "mw-mod-structure", "mw-mod-survey", "mw-mod-thermal", "mw-mod-vault", "mw-mod-waypoints", "mw-mod-worldext",
        "mw-physics", "mw-runtime", "mw-world",
    }),
    "mw-factory-host": ("crates/mw-factory-host", {
        "mw-circuit", "mw-controller", "mw-filter", "mw-program", "mw-script",
        "mw-camera", "mw-gridstore", "mw-items", "mw-logistics", "mw-machine", "mw-mod-camera", "mw-mod-endgame-site", "mw-mod-factory", "mw-mod-fluidfield", "mw-mod-logistics", "mw-mod-machine",
        "mw-mod-plant", "mw-mod-power", "mw-mod-research", "mw-mod-powerplant", "mw-mod-seaport", "mw-mod-storage", "mw-mod-structure", "mw-plant-hall", "mw-plant-line", "mw-power", "mw-runtime", "mw-save", "mw-vehicle-plan", "mw-world", "mw-worldgen",
    }),
    "mw-pack-host": ("apps/mw-pack-host", {"mw-runtime"}),
    "mw-play": ("client/play", {
        "glam", "mw-actions", "mw-behavior", "mw-combat", "mw-command", "mw-construct", "mw-content", "mw-crew", "mw-core", "mw-crops", "mw-diet", "mw-factory-host", "mw-fleet", "mw-rehearsal", "mw-fluidfield",
        "mw-gear", "mw-genome", "mw-forge-ring", "mw-items", "mw-landmark", "mw-motion", "mw-ring", "mw-space", "mw-space-mesh", "mw-space-store", "mw-space-walk", "mw-logistics", "mw-machine",
        "mw-mod-actors", "mw-circuit", "mw-mod-blast", "mw-mod-blocks", "mw-mod-combat", "mw-mod-containers", "mw-mod-diet", "mw-mod-drops",
        "mw-mod-economy", "mw-mod-environment", "mw-mod-farm", "mw-mod-fluidfield", "mw-mod-husbandry", "mw-mod-logistics",
        "mw-mod-machine", "mw-mod-physics", "mw-mod-player", "mw-mod-power",
        "mw-mod-structure", "mw-mod-terrain", "mw-mod-vault", "mw-mod-vitals",
        "mw-pack-host", "mw-packs", "mw-physics", "mw-player", "mw-player-store", "mw-power", "mw-migrate", "mw-runtime",
        "mw-casting", "mw-ruins", "mw-sites", "mw-hamlet", "mw-sandbox", "mw-village", "mw-voyage",
        "mw-save", "mw-scene", "mw-sculpt", "mw-stream", "mw-trace", "mw-vault", "mw-vault-host", "mw-vault-site",
        "mw-vehicle-plan", "mw-vitals", "mw-world", "mw-worldgen", "mw-transport",
    }),
    "mw-network": ("network", {
        "anyhow", "mw-accounts", "mw-portmap", "mw-ruins", "mw-sites", "mw-hamlet", "aws-lc-rs", "mw-actions", "mw-camera", "mw-core", "mw-factory-host", "mw-vault-host", "mw-rehearsal", "mw-items", "mw-journal", "mw-mod-factory", "mw-mod-logistics", "mw-mod-actors", "mw-mod-containers", "mw-mod-diet",
        "mw-casting", "mw-voyage", "mw-cheats", "mw-circuit", "mw-command", "mw-construct", "mw-crew", "mw-mod-blast", "mw-mod-blocks", "mw-mod-claims", "mw-mod-combat", "mw-mod-economy", "mw-mod-waypoints",
        "mw-mod-drops", "mw-mod-environment", "mw-mod-farm", "mw-mod-husbandry", "mw-mod-physics",
        "mw-mod-player", "mw-mod-terrain", "mw-mod-vitals",
        "mw-behavior",
        "mw-pack-host", "mw-packs", "mw-physics",
        "mw-fleet", "mw-forge-ring", "mw-vehicle-plan", "mw-motion", "mw-ring", "mw-space", "mw-space-store", "mw-space-walk",
        "mw-player-db", "mw-player-store", "mw-runtime", "mw-sandbox", "mw-transport",
        "mw-village", "mw-voyage", "serde", "mw-console-gateway", "mw-map", "mw-map-world", "mw-maptile", "serde_json",
        "mw-save", "mw-sculpt", "mw-session", "mw-telemetry", "mw-crashdump", "mw-wire", "mw-world", "mw-worldgen",
        "quinn", "quinn-proto", "rcgen", "rustls", "tempfile",
        "tokio", "tokio-rustls", "webpki-roots", "miniz_oxide",
    }),
}
