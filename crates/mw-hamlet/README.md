# mw-hamlet

世界里自然出现的小村：选址、房屋布局和生成阶段。只依赖种子与高度来源，不读邻区块。

- `sites_in` / `site_in_cell`：哪些单元有村子。
- `block_at`：村子占用的每一格是什么。
- `HamletStage`、`dress`：接到默认预设的生成器上，单机和服务端共用。
- `residents`、`landmarks`：宿主据此请村民住进来，并认出这一带确实生成过村子。

村民与交易在 `mw-village`，本包不认识生物和存档。
