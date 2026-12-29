# VidCraft API Key 配置指南

> **重要：VidCraft 不内置任何 API Key。所有 AI 服务的 Key 需用户自行申请并配置。**

## 配置文件位置

```
~/.vidcraft/config.toml
```

首次运行时，VidCraft 会使用默认值（离线模式）。创建该文件并填入 API Key 即可启用在线 AI 功能。

## 配置模板

```toml
[ai.llm]
provider = "openai"        # openai | claude | deepseek | local
api_key = "sk-..."         # 你的 API Key
model = "gpt-4o"           # 或 gpt-4o-mini, claude-sonnet-4-20250514, deepseek-chat
# base_url = "http://localhost:8080/v1"  # 本地 llama.cpp 等

[ai.image]
provider = "openai"        # openai | stability | local_comfyui
api_key = "sk-..."
model = "dall-e-3"
# base_url = "http://localhost:8188"  # 本地 ComfyUI

[ai.video]
provider = "runway"        # runway | kling | wan | pika
api_key = "key_..."
model = "gen-3"

[ai.tts]
provider = "edge"          # edge 免费无需 Key，也可 elevenlabs | openai | azure
# api_key = ""             # edge 留空即可
voice = "zh-CN-XiaoxiaoNeural"

[app]
output_dir = "./output"
language = "zh-CN"
max_concurrency = 4

[export]
default_platform = "douyin"
codec = "h264"
bitrate_mbps = 6.0
```

## 各 AI 功能需要的 API

| 功能 | 需要配置的 API | 推荐服务 | 免费额度 |
|------|:---:|------|------|
| 风格融合推理（LLM） | `ai.llm` | OpenAI / Claude / DeepSeek | DeepSeek 有免费额度 |
| 分镜规划（LLM） | `ai.llm` | 同上 | 同上 |
| AI 图像生成 | `ai.image` | DALL-E / Stable Diffusion | SD 本地部署免费 |
| AI 视频生成 | `ai.video` | Runway / Kling / Wan | 较少 |
| TTS 语音合成 | `ai.tts` | Edge TTS（免费） | Edge 完全免费 |

## 离线可用的功能（无需任何 API Key）

以下功能完全不依赖外部 API，始终可用：

- ✅ 视频解码/编码/裁剪（FFmpeg）
- ✅ 切镜检测（HSV 直方图差分）
- ✅ 色调分析（k-means 主导色 + 色温/饱和度/对比度）
- ✅ 构图分析（比例/主体位置/画面占比）
- ✅ 音频分析（BPM 自相关、人声/BGM 启发式判定）
- ✅ 模板结构检测（切镜位置 + 分段）
- ✅ 动画时间轴（关键帧 + 9 种缓动）
- ✅ 调色（FFmpeg eq / colorbalance 滤镜）
- ✅ 转场（dissolve ≥25% 时 xfade + acrossfade，否则硬切）
- ✅ 多平台导出（6 平台）
- ✅ 风格相似度比对与返工（最多 3 轮）

> 尚未实现（路线图）：运镜光流分析、OCR 字幕样式、品牌水印检测。
> 这些维度在 `.style` 中保留字段，未提取时使用默认值 + confidence 0。

## 月费估算（中用量创作者）

| 服务 | 月费估算 |
|------|---------|
| LLM（GPT-4o-mini） | $5-15 |
| 图像生成（DALL-E 3） | $0-10 |
| 视频生成（Runway） | $20-100（可选） |
| TTS（Edge 免费） | $0 |
| **合计** | **$5-125** |

> 大部分创作场景（日常 vlog、风景、技能类）仅需 LLM + 用户自拍素材，月费可控制在 $5-15。

### Speech recognition (subtitles)

`--transcribe` / `vidcraft transcribe` use the **LLM** provider block, because Whisper is exposed on the
same OpenAI-compatible base URL:

```toml
[ai.llm]
provider = "openai"
api_key = "sk-…"
base_url = "https://api.openai.com/v1"   # or your local faster-whisper / whisper.cpp server
model = "whisper-1"                       # transcription model name
```

No extra key or section is required; if `api_key` is empty the command fails with a clear message and
everything else keeps working offline.

### Text-to-speech (`vidcraft say`, `generate --tts`)

| provider | key | notes |
|---|---|---|
| `edge` (default) | none | Microsoft Edge voices over `wss://`; if the network path is blocked it falls back to SAPI automatically |
| `teleai` | required | 天翼 AI (星辰语音) over `wss://…/xingTtsStreaming/llm-tts`; needs `base_url` + `app_id` |
| `sapi` | none | **Windows only, fully offline**: ships `Microsoft Huihui Desktop` (zh-CN) / `Microsoft Zira` (en-US) |
| `openai` | required | `/audio/speech` |

```toml
[ai.tts]
provider = "sapi"                       # or "edge" / "openai"
voice = "Microsoft Huihui Desktop"      # optional
```

### Cloud speech recognition

```toml
[ai.asr]
provider = "teleai"                                  # or "openai" (any compatible API)
base_url = "https://api-maas.teleai.com.cn"
app_id   = "env:TELEAI_APP_ID"                       # X-APP-ID header
api_key  = "env:TELEAI_API_KEY"
# model  = "whisper-1"                               # openai provider only
```

`vidcraft transcribe --api` / `vidcraft generate --transcribe --asr-api` use it.
TeleAI caps a request at **60 s / 4 MB**, so the audio is normalised to 16 kHz mono
first and longer files are rejected with a clear message.

### Local speech recognition

`transcribe` looks for a whisper.cpp model in this order:
`$VIDCRAFT_WHISPER_MODEL` → `~/.vidcraft/models` → `D:/Tools/models/whisper` → `./models`
(largest `ggml-*.bin` wins). No config key needed; `--api` forces the HTTP provider instead.
