# VidCraft Desktop (Tauri v2)

原生桌面窗口，内嵌与 `vidcraft serve` 相同的本地 Web UI。

## 运行

```bash
cd desktop/src-tauri
cargo run --release
```

启动时会自动在 `127.0.0.1:7765` 启动 VidCraft Web 服务，并打开原生窗口加载该页面。

## 使用 Tauri CLI（可选）

```bash
cd desktop
npm install
npm run dev      # 开发
npm run build    # 打包安装包
```
