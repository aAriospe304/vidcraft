# VidCraft

<p align="center">
  <img src="docs/logo.svg" alt="VidCraft" width="200"/>
</p>

<p align="center">
  <strong>开源视频风格提取与自动生成引擎</strong>
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache%202.0-blue.svg" alt="License"></a>
  <a href="https://github.com/vidcraft/vidcraft"><img src="https://img.shields.io/github/stars/vidcraft/vidcraft" alt="Stars"></a>
</p>

---

## 一句话定位

**上传任意参考视频 → AI 拆解出完整风格 DNA → 输入一句话创意 → 自动生成同风格新视频。**

覆盖全部 64 类视频博主，从日常 vlog 到娱乐八卦速报，离线视频处理 + 在线 AI 推理可配。

## 核心闭环

```
参考视频 ──→ [风格提取] ──→ .style 风格文件 ──┐
                                              ├──→ [后期合成] ──→ 最终视频
用户创意 ──→ [内容生成] ──→ 分镜 + 素材 ──────┘
```

## 功能特性

- **12 维度风格提取** — 节奏/色调/运镜/转场/字幕/音频/构图/模板结构/博主类型/情绪/品牌/平台
- **一句话成片** — 输入「今天去成都吃了一顿火锅」→ 自动规划分镜、匹配素材、生成动画、合成视频
- **64 类博主全覆盖** — 从日常 vlog 到娱乐八卦速报，每类有专属风格预设和动画包
- **风格复刻** — 上传喜欢的博主视频 → 提取 .style → 用自己的内容生成同风格视频
- **26 个动画预设包** — 美食/数码/知识/户外/美妆/资讯/无声/剧情……
- **量产模式** — 上传模板视频 → 提取模板结构 → 批量输入文案 → 秒级出片
- **多平台自适应导出** — 抖音/B站/小红书/视频号/YouTube 一键适配
- **风格市场** — .style 文件上传/下载/混搭/评分，极轻量（5-50KB）
- **WASM 插件系统** — 自定义风格提取器/动画/转场/导出/素材源

## 离线与在线

| 功能 | 离线 | 说明 |
|------|:--:|------|
| 视频解码/编码 | ✓ | FFmpeg 本地 |
| 风格视觉分析（色调/构图/切镜） | ✓ | 本地分析（Rust + FFmpeg） |
| 音频分析（BPM/分离/分类） | ✓ | 本地 DSP |
| 动画叠加 + 调色 + 导出 | ✓ | FFmpeg 滤镜 |
| LLM 分镜规划 | ✗ | 需配置 OpenAI/Claude/DeepSeek API Key |
| AI 图像/视频生成 | ✗ | 需配置对应 API Key |
| TTS 语音合成 | ✗ | 默认使用免费 Edge TTS或额外配置 |
| 风格市场 | ✗ | 待定 |

> **项目不内置任何 API Key。** 用户自行申请并填入 `~/.vidcraft/config.toml`。详见 [CONFIG.md](CONFIG.md)。

## 快速开始

### 前置要求

- [Rust](https://rustup.rs/) 1.80+
- [FFmpeg](https://ffmpeg.org/) 6.0+
- Python 3.11+（本地 AI 推理）

### 安装

```bash
# 克隆仓库
git clone https://github.com/vidcraft/vidcraft.git
cd vidcraft

# 编译
cargo build --release

# 提取风格
./target/release/vidcraft extract reference_video.mp4 -o my_style.style

# 生成视频
./target/release/vidcraft generate "今天去成都吃了火锅" -s my_style.style -o output.mp4

# 批量生产
./target/release/vidcraft batch -s template.style -t texts.txt -o batch_output/

# 导出 64 个内置博主类型预设 .style
./target/release/vidcraft presets --out styles/

# 风格混搭（把 donor 的 color/transitions 字段混入 base）
./target/release/vidcraft mix base.style donor.style --fields color,transitions -o mixed.style

# 启动本地 Web UI（浏览器打开 http://127.0.0.1:7765）
./target/release/vidcraft serve

# WASM 插件（wasmtime 沙箱执行）
./target/release/vidcraft plugin install plugins/example-text-suffix/text-suffix.wat
./target/release/vidcraft plugin run text-suffix '{"hello":1}'
```

### 桌面端（Tauri v2）

```bash
cd desktop/src-tauri
cargo run --release    # 原生窗口 + 内嵌 Web UI（自动在 7765 启动本地服务）
```

生成命令支持 `--materials`（用户素材，可多个）、`--bgm`（背景音乐）、`--duration`（目标时长）、
`--platform`（6 平台）、`--blogger-type`（博主类型码）。未配置 API Key 时自动降级为离线模式
（模板分镜 + 占位素材或用户素材）。

### 配置 AI API Key

```bash
mkdir -p ~/.vidcraft
cp config.example.toml ~/.vidcraft/config.toml
# 编辑 ~/.vidcraft/config.toml，填入你的 API Key
```

## 项目结构

```
vidcraft/
├── crates/
│   ├── vidcraft-core/        # 核心类型、64 类博主、.style 数据结构、配置
│   ├── vidcraft-style/       # 风格提取引擎（切镜/色调/构图/音频 + LLM 融合）
│   ├── vidcraft-content/     # 内容生成（分镜+素材策展）
│   ├── vidcraft-animation/   # 动画引擎（关键帧+9种缓动+29动画预设包）
│   ├── vidcraft-composer/    # 后期合成（调色+动画叠加+BGM+导出）
│   ├── vidcraft-template/    # 量产模板引擎（模板提取+关键词触发+批量填空）
│   ├── vidcraft-market/      # 风格市场 HTTP 客户端
│   ├── vidcraft-plugins/     # 插件管理（WASM 校验+manifest）
│   ├── vidcraft-ai-gateway/  # AI API 统一网关（OpenAI/Claude/DeepSeek/Edge TTS）
│   ├── vidcraft-pipeline/    # 全流程编排器
│   └── vidcraft-cli/         # CLI 工具
├── desktop/                  # Tauri v2 桌面端（原生窗口 + 本地 Web UI）
├── plugins/                  # 官方插件示例（WAT / WASM）
├── styles/                   # 内置默认 .style 风格库
├── plugins/                  # 官方插件
├── docs/                     # 文档
└── tests/                    # 测试
```

## 路线图

- [x] Phase 0: 项目骨架 + 核心类型系统（64 类博主 + .style 格式）
- [x] Phase 1: 风格提取（FFmpeg 解码 + 切镜/色调/构图/音频分析 + LLM 融合）
- [x] Phase 2: 风格复刻（分镜 + 素材 + 动画时间轴 + 合成 + 6 平台导出）
- [x] Phase 3: 量产模式（模板提取 + 批量填空）+ 风格市场客户端 + 插件管理
- [x] Phase 3.5: wasmtime 插件沙箱执行（fuel 限制 + 内存限制 + 零 import）
- [x] Phase 4: Web UI（`vidcraft serve`）+ Tauri v2 桌面端 + 中英双语 UI
- [ ] Phase 4 其余: 移动端（Tauri Mobile）+ 完整 i18n 覆盖

## 贡献

欢迎贡献！详见 [CONTRIBUTING.md](docs/CONTRIBUTING.md)。

## 协议

Apache License 2.0 © VidCraft Contributors

---

**VidCraft = 任意视频的风格提取器 + 一句话成片的自动生成引擎。**
