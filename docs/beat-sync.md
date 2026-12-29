# 音乐卡点 + 配音驱动剪辑（Beat sync & voiceover editing）

博主的工作流通常是：**自己拍素材 → 自己录音配音 → 选一首 BGM → 画面跟着鼓点切、字幕跟着人声走**。
VidCraft 现在把这条链路做成了离线可用的功能，全部不需要 API Key。

```
你的素材 (mp4/jpg)  ┐
你的配音 (wav/mp3)  ├──►  节拍网格 (BPM + 拍点)  ┐
你的 BGM  (mp3/wav) ┘    人声断句 (语音区间)      ├──►  剪辑计划 (每镜起止)  ──►  FFmpeg 合成
                                                  ┘        ↑
                                              你调参数：每几拍切 / 吸附容差 / 最短镜头 / 字幕
```

## 1. 三条命令看懂

```bash
# ① 这首歌多少 BPM、拍点在哪
vidcraft beats music.mp3

# ② 只出剪辑计划，不出片（改参数反复看，1 秒级）
vidcraft cutlist --bgm music.mp3 --voiceover take1.wav --beats-per-cut 4

# ③ 出片：配音是主音轨，BGM 在人声出现时自动让位（ducking）
vidcraft generate "沉浸式下厨" -s styles/C1ImmersiveCooking.style \
  -o out.mp4 \
  --materials a.mp4 b.mp4 \
  --bgm music.mp3 --voiceover take1.wav \
  --beats-per-cut 4 --duration 15 \
  --line "先热锅" --line "再下油" --line "最后翻炒"
```

`--beat-sync` 与 `--beats-per-cut N` 等价于「开卡点」；只给 `--voiceover` 不给 `--bgm` 就是纯人声驱动。

## 2. 剪辑计划是怎么算出来的

`vidcraft-beat` crate（纯 Rust，22.05 kHz 单声道 PCM，FFmpeg 只负责解码）：

| 步骤 | 做法 | 说明 |
|---|---|---|
| 包络 | 10 ms 帧 RMS + 150 Hz 低通分支 | 低频分支对应底鼓/贝斯，卡点主要靠它 |
| 起音 | 对数能量上升沿（整流），双带加权 | 归一化到 0..1 |
| 速度 | 起音包络自相关（0.34–0.9 s 周期），再折回音乐区间 | 120 BPM 的 8 分音符 hi-hat 会被误读成 240，折回后仍是 120 |
| 相位 | 在整周期内搜索「拍点起音能量最大」的偏移 | 输出 `offset_sec` + 绝对拍点表 |
| 人声 | RMS 双阈值 + 迟滞（0.12 s 起、0.22 s 停）+ 合并 0.18 s 以内间隙 | 输出语音区间、总语音时长、最长停顿 |
| 计划 | 拍点 / 断句 / 混合三种策略 | 见下 |

三种计划：

* **Beats** — 每 `N` 拍切一次；`N` 未指定时由风格的 `avg_shot_duration_sec` 反推，并自动抬到「不短于 `min_shot_sec`」。
* **Voice** — 每个断句一个镜头，超过 `max_shot_sec` 的句子均分，句间停顿保留为独立镜头（画面不会停在静止感最强的空镜上）；句界在容差内吸附到拍点。
* **Hybrid**（默认，配音 + BGM 都有）— 人声断句吸附到拍点（容差放大到 `max(0.12, 拍长×0.35)`，上限 0.30 s），**长停顿里用拍点补切**，让没说话的地方画面也踩着鼓点。

产物 `EditPlan` 里带 `shots[]`（起止 + 时长）、`captions[]`（时间窗 + 文本）、`snapped_cuts`（几个切点正好落在拍上）。管线把它直接当作分镜；`rhythm.beat_sync.pulse` 打开时，动画 cue 也会被吸附到最近的拍点，于是文字/贴纸是在重拍上弹出来的，而不是随便漂着。

## 3. 可调参数（这就是「自由调节」）

| CLI | 作用 | 默认 |
|---|---|---|
| `--bgm <file>` | BGM，也是拍点来源 | 无 |
| `--voiceover <file>` | 你的配音，成为主音轨 | 无 |
| `--beat-sync` | 开卡点 | 关 |
| `--beats-per-cut N` | 每 N 拍切一刀（隐含开启卡点） | 由风格反推 |
| `--snap <sec>` | 断句边界允许移动的最大距离 | `0.12` / 风格值 |
| `--duration <sec>` | 成片时长 | 音频长度 |
| `--line "…"` | 字幕，一行一句，按断句顺序绑定 | 无字幕 |
| `--cut-list` | 只打印计划，不渲染 | — |

`.style` 里也可以固化这些偏好（`rhythm.beat_sync`），旧文件没有该字段时按「关闭」处理：

```json
"rhythm": {
  "avg_shot_duration_sec": 2.0,
  "beat_sync": {
    "enabled": true,
    "beats_per_cut": 4,
    "snap_tolerance_sec": 0.12,
    "min_shot_sec": 0.6,
    "pulse": true      // 动画 cue 吸附到拍点（重拍弹出）
  }
}
```

优先级：CLI / API 参数 > `.style` > 内置默认。

## 4. 字幕：三种来源

| 来源 | 命令 | 说明 |
|---|---|---|
| **本地听写（推荐，零成本）** | `--transcribe` / `vidcraft transcribe` | FFmpeg 内置 whisper 滤镜 + 本地 `ggml-*.bin` 模型，**离线、无 Key** |
| 云端听写 | `--transcribe --api` / `--asr-api` | OpenAI 兼容 `/audio/transcriptions`，或 `ai.asr.provider = "teleai"` 走天翼星辰语音（返回简体+标点） |
| 自己写的字幕 | `--captions-file subs.srt` | 纯离线，cue 时间当断句边界，有 BGM 时吸到拍点 |
| 不需要字幕 | 只给 `--voiceover` | VAD 断句驱动剪辑，不烧字幕 |

### 4.1 本地 whisper 模型

```bash
# 放到任一位置即可被自动发现（按这个顺序，最大模型优先）：
#   $VIDCRAFT_WHISPER_MODEL  →  ~/.vidcraft/models  →  D:/Tools/models/whisper  →  ./models
curl -L -o D:/Tools/models/whisper/ggml-base.bin \
  https://hf-mirror.com/ggerganov/whisper.cpp/resolve/main/ggml-base.bin   # 142 MB

vidcraft transcribe take1.wav -o take1.srt --lang zh
# → Transcribing locally with …/ggml-base.bin (gpu: true)
```

* `ggml-tiny`（75 MB）只能做冒烟测试，错字明显；`base`（142 MB）日常可用；`small`（466 MB）更准。
* 转写结果会做三件事：**重叠裁剪**（whisper 队列窗口会重叠）、**幻觉过滤**（"字幕:…"、"Thanks for
  watching"、"请不吝点赞"）、**重写为规范 SRT**（1 起始编号）。
* 识别出的是繁体中文时不会自动转简体 —— 需要简体请用 `ggml-small` 或手动校对。

### 4.2 文字 → 口播成片（无麦克风）

```bash
vidcraft generate "一口锅的下班晚饭" -s styles/C1ImmersiveCooking.style -o out.mp4 \
  --materials a.mp4 b.mp4 --bgm music.mp3 --duration 9 \
  --tts "下班回家做一口热饭。先热锅，再下油，最后翻炒。" --lang zh --transcribe
```

流程：TTS 合成 → 本地听写 SRT → cue 时间当切点（吸拍到拍点）→ 烧字幕 → 人声为主音轨、BGM 侧链避让。
实测：4 镜 / 9.00s / **3/3 切点在拍上** / 字幕 5 条全部烧入。

### 4.3 字幕是怎么画的

**长 cue 会按拍点切开**：一条 6 秒的口播如果只对应一个镜头，画面就完全没有卡点；
超过「拍点间隔 × beats × 2」的 cue 会在最近的拍点上被切开（字幕仍然整条留在屏幕上），
实测 6 秒单句 → 3 镜、2/2 切点在拍上。成片长度取口播实际时长（ffprobe），不会被 `--duration` 撑长。

`edit_plan.subtitles` 保留**每一条 cue**（同一个镜头里有 3 条也全都烧），渲染走动画层：
`ElementType::Subtitle` 锚定底部（`y=h-text_h-56`、黑底 0.62），窗口严格等于 cue 区间；
卡点吸附**跳过字幕**，所以字幕不会跟着节拍抖。预设占位文案（`标题`/`日期`/`地点`/`剪辑`）会被替换成
视频主题或当天日期，同镜头重复项直接丢弃。

## 5. 音频混音

* 有配音 + 有 BGM：BGM 音量取 `style.audio.bgm.volume_db`（默认 −18 dB），
  再用 FFmpeg `sidechaincompress`（threshold 0.03、attack 15 ms、release 320 ms、
  ratio 由 `duck_db` 映射到 1–20）在人声出现时压低，之后 `amix` + `alimiter` 防削波。
* 只有配音：配音为主音轨，`apad` 补静音到视频长度（不会把画面截短）。
* 只有 BGM：循环铺底并与人声轨混音。

实测（合成素材，120 BPM 音乐 + 3 段配音）：
人声段 −23.5 dB，停顿段 −37.0 dB —— 人声清晰、BGM 只在空档里露头。

## 6. Web UI / API

`vidcraft serve` 的生成表单新增：背景音乐、配音录音、音乐卡点开关、每几拍切一次、字幕多行输入。
`POST /api/generate` 接受同样的字段，并在响应里返回 `edit_plan`（JSON），前端会显示「几个镜头 / 几个切点在拍上」。

```json
{
  "text": "沉浸式下厨",
  "style": "styles/C1ImmersiveCooking.style",
  "materials": ["a.mp4", "b.mp4"],
  "bgm": "music.mp3",
  "voiceover": "take1.wav",
  "beat_sync": true,
  "beats_per_cut": 4,
  "transcript": ["先热锅", "再下油"]
}
```

## 7. 边界与已知限制

* 拍点检测假设**速度稳定**；变速 / 自由节奏的音乐（古典、部分 lo-fi）会给出弱置信度，此时自动退回按断句或默认节奏剪。
* 不配 Key 时没有自动听写：字幕文本来自 `--line`、`--captions-file` 或 `transcript`。
  配上 LLM Key 后 `--transcribe` 会走 Whisper 兼容接口（`ai.llm.base_url` 指哪用哪，
  本地 faster-whisper / whisper.cpp server 同样可用）。
* 听写质量取决于录音：背景噪声大、多人抢话时句子切分会变碎，建议先 `vidcraft transcribe` 出 SRT
  手动校对再出片。
* 卡点切分不改变素材本身的运动；镜头内「运镜」仍沿用已有能力，不做光流重定时。
* 极端 BPM（< 54 或 > 175）会被折进音乐区间，可能与原曲的实际计拍不同，此时用 `--beats-per-cut` 反向校正即可。