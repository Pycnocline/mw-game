# 网页控制台前端

静态页面，无构建步骤、无第三方库、无 Rust 依赖。设计见 `docs/design/web/`。当前只有前端壳：用 `mock/views.json` 的样例视图渲染总览与基地页，字段按 `architecture-api.md` 第 2 节。网关与真实数据在后续批次接入，接入时只替换 `app.js` 里取数的一处。

本地查看：

```sh
cd web && python3 -m http.server 8080
```

然后打开 `http://127.0.0.1:8080/`。
