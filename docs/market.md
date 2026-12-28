# 风格市场（Style Market）自托管指南

`.style` 文件本来就是可移植的 JSON（5–50 KB），VidCraft 的市场就是「一个目录 + 三个接口」。
`vidcraft market serve` 让这台机器直接变成一个市场，`vidcraft market search/download/upload`
作为客户端对接它 —— 不需要任何外部服务或账号。

## 1. 起服务

```bash
vidcraft market serve --dir market-styles --port 7766
# VidCraft Style Market: http://127.0.0.1:7766/api/v1/styles  (root: market-styles)
```

| 参数 | 默认 | 说明 |
|---|---|---|
| `--dir` | `market-styles/` | 存放 `.style` 的目录（不存在会自动创建） |
| `--port` | `7766` | 监听端口 |
| `--bind` | `127.0.0.1` | 改成 `0.0.0.0` 才会对局域网开放 |

浏览器直接打开 `http://127.0.0.1:7766/` 有一个只读列表页；客户端走下面三个接口。

## 2. 接口

| 方法 | 路径 | 作用 |
|---|---|---|
| `GET` | `/api/v1/health` | `{ok, name, version, styles}` |
| `GET` | `/api/v1/styles?q=&blogger_type=&limit=` | 列表（`q` 匹配名称/博主类型/作者/标签） |
| `GET` | `/api/v1/styles/{id}` | 下载 `.style` 原文 |
| `POST` | `/api/v1/styles` | 上传 `.style`（JSON body），返回 `{style_id}` |

`style_id` 会被校验成 `[A-Za-z0-9_-]`，所以路径穿越（`../`）不可能发生；
上传时会先过 `StyleProfile::from_json` 校验，非法 JSON 直接被 400 拒绝。

## 3. 客户端

```bash
# 上传自己的风格
vidcraft market --server http://127.0.0.1:7766/api/v1 upload styles/C1ImmersiveCooking.style
# → Uploaded style '沉浸式美食制作' — id: b3e83a7b-…

# 搜索（中文名、博主类型码都能搜）
vidcraft market --server http://127.0.0.1:7766/api/v1 search 沉浸
# → [5.0★] 沉浸式美食制作 (C1ImmersiveCooking) — 1 downloads — id: b3e83a7b-…

# 下载到本地，直接拿去生成
vidcraft market --server http://127.0.0.1:7766/api/v1 download b3e83a7b-… --output my.style
```

`--server` 默认指向 `https://market.vidcraft.dev/api/v1`（尚未上线，会 502/超时），
所以自托管时记得显式传地址。

## 4. 局域网共享 / 可选项

```bash
vidcraft market serve --dir D:/styles-market --port 7766 --bind 0.0.0.0
```

没有鉴权、没有配额 —— 只适合可信网络。要公网暴露，请放在带 TLS 与鉴权的反向代理后面
（Caddy/Nginx + Basic Auth 即可）。

## 5. 已知边界

* 列表里的 `downloads` 是占位计数（1 表示文件存在），没有真实统计。
* 没有评分、评论、版本历史、删除接口 —— 目录内容就是全部真相，直接改文件即可。
* 断点续传/分片上传未做；`.style` 只有几十 KB，普通 POST 足够。

## 6. 实现位置

* 服务端：`crates/vidcraft-cli/src/market_server.rs`（tokio + 手写 HTTP/1.1，无框架依赖）
* 客户端：`crates/vidcraft-market/src/lib.rs`（reqwest；指向 loopback 时自动绕过系统代理，
  否则 Windows 上的 Clash 之类会把 `127.0.0.1` 请求变成 502）