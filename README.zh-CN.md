# VidCraft

<p align="center">
  <img src="docs/logo.svg" alt="VidCraft" width="120"/>
</p>

<h3 align="center">提取任意视频的风格 DNA，用一句话生成同风格新视频</h3>

<p align="center">
  <a href="README.md">English</a> · <b>简体中文</b>
</p>

<p align="center">
  <a href="https://github.com/aAriospe304/vidcraft/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/aAriospe304/vidcraft/actions/workflows/ci.yml/badge.svg"></a>
  <a href="LICENSE"><img alt="License" src="https://img.shields.io/badge/license-Apache--2.0-blue.svg"></a>
  <a href="https://github.com/aAriospe304/vidcraft/releases"><img alt="Release" src="https://img.shields.io/github/v/release/aAriospe304/vidcraft?color=6c4cff"></a>
  <a href="https://github.com/aAriospe304/vidcraft/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/aAriospe304/vidcraft?style=social"></a>
  <img alt="Rust" src="https://img.shields.io/badge/rust-1.88%2B-orange">
</p>

<p align="center">
  <img src="docs/demo.gif" alt="VidCraft 演示：参考视频 → .style → 同风格生成视频" width="400"/>
</p>

<p align="center">
  <sub>真实运行：参考视频 → 提取 <code>.style</code>（6.8 秒，纯离线）→ 你自己的平淡偏冷素材
  → 按参考视频的色调/对比度重新调色并叠加字幕（<b>相似度 98.4%</b>，1 轮审核）。
  <a href="tests/fixtures/demo/README.md">复现方式</a> ·
  <a href="https://github.com/aAriospe304/vidcraft/releases/download/v0.1.0/demo-vidcraft-1080x1920.mp4">12 秒演示视频（mp4）</a></sub>
</p>

<p align="center">
  <img src="docs/demo-beat.gif" alt="VidCraft 音乐卡点演示：切点全部落在拍上" width="300"/>
</p>

<p align="center">
  <sub>音乐卡点：从 BGM 检测到 120 BPM，每 2 拍切一刀 —— <b>5/5 个切点踩在拍上</b>，
  顶部的青色条每次重拍闪一下。<a href="docs/beat-sync.md">实现细节</a></sub>
</p>

**VidCraft** 是 Rust 编写的开源、离线优先的视频风格引擎。

上传任意参考视频 → 提取出可移植的 `.style` 文件（5–50 KB JSON，12 维度风格档案）→
输入一句话创意 → 自动分镜、匹配素材、生成动画、调色合成、多平台导出同风格新视频。

- 📝 **字幕跟着人声走** —— 有 SRT 就直接烧（**纯离线**：cue 时间当断句边界，有 BGM 时吸附到拍点）；
  没有就 `--transcribe` 走 Whisper 兼容接口自动听写，先生成 `.srt` 再出片。
- ☁️ **中文云语音** —— 天翼 AI（星辰语音）作为一等公民双向支持：`ai.asr.provider = "teleai"`
  把音频转成**简体**中文逐句字幕（带时间戳），`ai.tts.provider = "teleai"` 走 WebSocket 合成口播；
  与下面的本地/离线链路并存，密钥可写成 `env:NAME` 不落盘。
- 🎙 **不用麦克风、不用 Key 的口播 + 字幕** —— `vidcraft say "文案"` 生成配音（Edge TTS over WebSocket，
  失败自动回退 Windows SAPI 离线语音），再用**本地 whisper 模型（FFmpeg 内置）**听写成 `.srt`：
  不联网、不需要 Key。一条命令把文稿变成带口播、字幕、卡点的成片：`generate --tts "…" --transcribe`。
- 🧪 **实测而非猜测** —— 运镜来自帧间块匹配（静止/摇镜/手持占比），字幕区域来自时序边缘带聚类
  （位置/高度/出现率）；LLM 仍可在上层做增强。
- 🎨 **调色可搬走** —— `vidcraft lut` 把风格调色烘成标准 `.cube` 3D LUT（Resolve/Premiere/OBS 可用），
  `generate --lut` 直接套用；`--gpu` 走 NVENC 编码，`--transition` 可选任意 xfade 转场。
- 🔊 **粗略人声分离** —— `vidcraft separate mix.mp3` 输出中心（人声）与侧向（伴奏）两条 stem，
  用于 ducking 或快速伴奏床（明确不是神经网络分离）。
- 🥁 **音乐卡点 + 自己的配音** —— 素材 + 你录的配音 + 一首 BGM：自动检测 BPM 与拍点，**画面踩着鼓点切**，字幕窗口跟着断句走，人声一出现音乐自动压低，动画在重拍上弹一下。用 `--beats-per-cut` / `--snap` / `--duration` 随调，`vidcraft cutlist` 可以先看计划再出片。详见 [`docs/beat-sync.md`](docs/beat-sync.md)。
- 🎬 **风格提取** — FFmpeg + Rust 本地视觉/音频分析（切镜、色调、构图、BPM、人声/BGM 检测），可选 LLM 增强情绪与博主类型
- ✍️ **一句话成片** — LLM 分镜 + 离线模板降级，不配 Key 也能跑
- 🧬 **64 类博主** — 9 大类全覆盖，每类有默认风格预设（`styles/`）与动画包
- 🎞 **29 个动画预设包** — 文字/数据组件/贴纸/进度条/转场，9 种缓动（bounce/elastic/spring/bezier）
- 🏭 **量产模式** — 模板结构提取 → 文案批量填空 → 批量出片
- 🧩 **风格混搭** — A 的色调 + B 的节奏，合成新 `.style`
- 🏪 **风格市场** —— `vidcraft market serve` 把一个 `.style` 目录变成可搜索的市场
  （`/api/v1/styles`），`vidcraft market search|download|upload --server …` 是客户端。
  不需要外部服务、不需要账号。见 [`docs/market.md`](docs/market.md)。
- 🔌 **WASM 插件** — wasmtime 沙箱（燃料计量 + 64MB 内存上限 + 零 import）
- 🖥 **Web UI + 桌面端** — `vidcraft serve` 本地网页 UI；`desktop/` 为 Tauri v2 原生窗口
- 📤 **6 平台导出** — 抖音 / B站 / 小红书 / 视频号 / YouTube / Instagram

---

## 快速开始

**依赖：** Rust 1.88+、FFmpeg 6+（`ffmpeg`/`ffprobe` 在 PATH 中）

```bash
git clone https://github.com/aAriospe304/vidcraft.git
cd vidcraft
cargo build --release

# 1. 提取风格
./target/release/vidcraft extract reference.mp4 -o my_style.style

# 2. 一句话生成（可用自己的素材）
./target/release/vidcraft generate "雨夜在成都散步" \
    -s my_style.style -o out.mp4 \
    --materials clip1.mp4 clip2.mp4 --platform douyin --duration 15

# 3. 模板量产
./target/release/vidcraft batch -s template.style -t texts.txt -o batch_out/

# 4. 内置 64 个预设 / 风格混搭
./target/release/vidcraft presets --out styles/
./target/release/vidcraft mix base.style donor.style --fields color,transitions -o mixed.style

# 5. 本地 Web UI（http://127.0.0.1:7765）
./target/release/vidcraft serve

# 6. WASM 插件（沙箱执行）
./target/release/vidcraft plugin install plugins/example-text-suffix/text-suffix.wat
./target/release/vidcraft plugin run text-suffix '{"hello":1}'
```

### 桌面端（Tauri v2）

```bash
cd desktop/src-tauri
cargo run --release    # 原生窗口，自动在 7765 起本地服务
```

### Web UI

<p align="center">
  <img src="docs/webui.png" alt="VidCraft Web UI" width="720"/>
</p>

`vidcraft serve` 启动仅本机（127.0.0.1）的服务：浏览器里提取风格、生成视频、浏览 64 个内置预设。
Tauri 桌面端内嵌同一套 UI。

### 配置 AI Key（可选）

视频处理全部本地；LLM 分镜 / LLM 风格增强需要 Key：

```bash
mkdir -p ~/.vidcraft
cp config.example.toml ~/.vidcraft/config.toml   # 填入 OpenAI / Claude / DeepSeek / 图像 Key
```

详见 [CONFIG.md](CONFIG.md)。**项目不内置任何 API Key，离线管线无需 Key 即可运行。**

---

## 工作流程

<p align="center">
  <img src="docs/demo.png" alt="VidCraft 管线图" width="760"/>
</p>

```mermaid
flowchart LR
    V[参考视频] --> S[风格提取<br/>切镜·色调·构图·音频]
    S --> P[.style 档]
    T[一句话创意] --> SB[分镜规划<br/>LLM 或离线模板]
    SB --> M[素材策展<br/>用户素材 / AI 图 / 占位]
    P --> A[动画时间轴<br/>预设 + 缓动]
    M --> C[合成<br/>调色·裁剪·转场·叠加]
    A --> C
    C --> R[质量审核<br/>相似度，最多 3 轮返工]
    R --> O[多平台导出]
```

## 离线 / 在线

| 能力 | 离线 | 需 API Key |
|---|:--:|:--:|
| 视频解码/编码/裁剪 | ✅ | |
| 切镜、色调、构图、音频分析 | ✅ | |
| 动画叠加、调色、转场、导出 | ✅ | |
| 模板提取、批量填空、风格混搭 | ✅ | |
| 分镜规划（模板降级 / LLM） | ✅ 降级 | ✅ 更丰富 |
| 情绪 / 博主类型推断 | | ✅ |
| 缺素材 AI 生图 | 占位片段 | ✅ |
| TTS（Edge TTS 免费） | ✅ Edge TTS | ✅ 其他 |
| 风格市场 | | 待定 |

## 64 类博主

| 类别 | 数量 | 示例 |
|---|---:|---|
| A · 日常记录 | 8 | 日常 vlog、独居、通勤、宠物日常 |
| B · 风景旅行 | 8 | 航拍、City Walk、海岛慢生活 |
| C · 生活技能 | 8 | 沉浸式做饭、DIY、咖啡茶饮、健身 |
| D · 创意视觉 | 6 | 延时、慢动作、微缩、光绘 |
| E · 零表达 | 5 | 白噪音、通勤 POV、看云 |
| F · 小众垂直 | 8 | 老物件修复、工地、农活 |
| G · 新兴平台 | 6 | 直播切片、游戏风景、弹珠轨道 |
| H · 无主题 | 4 | 随机碎片、长期记录 |
| I · 同质化量产 | 11 | 娱乐八卦、比分速报、财经、数码评测 |

## WASM 插件

core wasm（无 WASI、无 import），wasmtime 沙箱：每次 1000 万燃料、64MB 内存上限、无文件/网络访问。

```
exports: memory · vidcraft_alloc(i32)->i32 · vidcraft_process(i32,i32)->i64
```

开发指南：[docs/plugin-sdk.md](docs/plugin-sdk.md)

## 路线图

- [x] 核心类型 · 64 类博主 · `.style` 结构
- [x] 风格提取（切镜/色调/构图/音频）+ 可选 LLM 融合
- [x] 生成链路：分镜 → 素材 → 动画 → 合成 → 审核返工
- [x] 模板量产 · 风格市场客户端 · 风格混搭
- [x] wasmtime 插件沙箱
- [x] Web UI（`vidcraft serve`）· Tauri v2 桌面端 · 中英双语 UI
- [x] CI（Win/macOS/Linux）· Release 二进制
- [ ] 深度离线分析：运镜（光流）、OCR 字幕、品牌水印
- [ ] 风格市场服务端（待定）· 移动端 · 完整 i18n

## 贡献

欢迎提交 Issue / PR — 见 [CONTRIBUTING.md](CONTRIBUTING.md) 与 [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)。
安全报告见 [SECURITY.md](SECURITY.md)。觉得有用请给个 ⭐。

## 协议

Apache License 2.0 © VidCraft Contributors。见 [LICENSE](LICENSE)。
