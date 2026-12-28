# VidCraft launch copy（可直接复制发布）

> 用法：先把 issue #4 的 demo GIF 做出来并放进 README 首屏，再按
> `docs/launch-checklist.md` 的顺序发布。以下文案里的 `[DEMO]` 全部替换成真实 GIF/视频链接。

---

## 1) Show HN（英文）

**Title**

```
Show HN: VidCraft – extract a video's style, then generate new videos in it
```

**Body**

```
I got tired of "template packs" — they force you into someone else's design instead of
letting you learn from a video you actually like.

VidCraft extracts a portable style profile (a `.style` file, 5–50 KB of JSON: shot rhythm,
color/temperature, transitions, composition, audio BPM, template structure) from any
reference video with FFmpeg + Rust, then takes one sentence plus your own footage and
produces a new video in that style: storyboard → material curation → animation timeline →
grade/trim/transition/overlay → export.

[DEMO]

Things that might be interesting:
- Offline-first. Extraction, grading, compositing, templates and export never call an API.
  LLM storyboard planning is optional and degrades to a template fallback without a key.
- `.style` is a plain JSON file, so it's diffable and shareable. There are 64 blogger-type
  presets shipped in the repo (daily vlog → sports score cards), and `vidcraft mix` merges
  the color of one style with the rhythm of another.
- Plugins run in a wasmtime sandbox with fuel metering and zero imports (no fs/net).
- Everything is Apache-2.0 Rust: 11 crates, ~8k lines, `vidcraft serve` gives a local web UI,
  and there's a Tauri desktop wrapper.

It does NOT bundle any AI keys, and the offline path is intentionally fully usable.

Known gaps (honest): camera-movement (optical flow) and OCR typography extraction are not
implemented yet — those profile fields currently default with confidence 0. The marketplace
server doesn't exist yet; only the client.

Repo: https://github.com/aAriospe304/vidcraft
```

---

## 2) r/rust（英文，重架构不重营销）

**Title**

```
VidCraft: an offline-first video style engine in 11 Rust crates (FFmpeg CLI, wasmtime sandbox)
```

**Body**

```
Sharing a project I've been building: a style-extraction + generation engine.

Architecture notes that might be useful to others:
- 11-crate workspace: core (types/schema/config) / style (extraction) / content (storyboard +
  material curation) / animation (keyframes, easing, presets) / composer (grade, trim, xfade,
  overlay, export) / template (mass production) / market (HTTP client) / plugins (wasmtime
  sandbox) / ai-gateway (OpenAI/Claude/DeepSeek/Edge TTS) / pipeline (orchestrator) / cli.
- FFmpeg is driven as a subprocess (no libav bindings) so builds stay simple and the binary is
  portable; filters used: eq, colorbalance, xfade/acrossfade, drawtext, concat.
- Plugin sandbox: core-wasm modules with `Config::consume_fuel(true)`, `StoreLimits` (64 MB),
  and no imports provided at all — plugins literally cannot touch the filesystem or network.
  ABI is 3 exports: memory + alloc + process.
- Review loop: after composing, the output is re-analyzed and compared to the target profile;
  it retries up to 3 times with damped grade corrections and keeps the best round.

What I'd like feedback on: the dot-style schema (docs/style-spec.md) and whether the
shot-duration-driven trim/loop approach in the composer is the right primitive.

https://github.com/aAriospe304/vidcraft
```

---

## 3) X / Twitter thread（英文，8 条）

```
1/ Every short-video creator learns a style from videos they like — then manually copies it:
   same pacing, same color, same caption rhythm. I built an open-source tool that turns that
   into a reusable file.
   [DEMO]
   https://github.com/aAriospe304/vidcraft

2/ Step 1: point it at a reference video.
   `vidcraft extract ref.mp4 -o style.style`
   It analyzes cuts, color/temperature, composition, audio BPM and template structure —
   all locally with FFmpeg + Rust. No API key.

3/ Output is a 5–50 KB JSON "style DNA": rhythm, color, camera, transitions, typography,
   audio, composition, template, blogger type, mood, branding, platform.
   Diffable. Versionable. Shareable.

4/ Step 2: one sentence + your footage.
   `vidcraft generate "rainy night walk in Chengdu" -s style.style --materials a.mp4 b.mp4`
   → storyboard → material curation → animation timeline → grade/trim/xfade/overlay → export.

5/ 64 blogger-type presets ship in the repo (immersive cooking, city walk, sports score cards,
   finance tickers…), each with its own animation pack. 29 animation presets, 9 easing curves.

6/ Mass production: extract a template structure once, then fill it from a text file and batch
   render. Same for style mixing: `vidcraft mix base.style donor.style --fields color,rhythm`.

7/ Plugins are wasm — wasmtime sandbox, fuel metering, 64 MB cap, zero imports. Write a custom
   analyzer or animation in any language that compiles to core wasm.

8/ Rust, Apache-2.0, ~8k lines, 11 crates, CI on win/linux/mac, prebuilt binaries, local web UI
   (`vidcraft serve`) + Tauri desktop.
   Honest gaps: optical-flow camera detection and OCR typography are still TODO.
   ⭐ https://github.com/aAriospe304/vidcraft
```

---

## 4) V2EX / 即刻 / 少数派（中文）

**标题**

```
做了个开源工具：把任何视频的「风格」提取成一个文件，再用一句话生成同风格新视频
```

**正文**

```
一直以来「模板」的问题在于：你只能套别人做好的样式，没法从你自己喜欢的视频里学到东西。

VidCraft 做的事：
1. 丢进一个参考视频 → 提取出 `.style` 文件（5–50KB JSON：镜头节奏、色调、转场、构图、
   音频 BPM、模板结构）
2. 输入一句话 + 你自己的素材 → 自动分镜、配素材、做动画、调色合成、按平台导出

[DEMO]

几个特点：
· 离线优先：提取、调色、合成、模板、导出全部本地跑；LLM 分镜可选，不填 Key 会自动降级
· `.style` 是纯 JSON，可以 diff、可以分享，仓库里内置 64 类博主预设（日常 vlog → 比分速报）
· 可以混搭：A 的色调 + B 的节奏（`vidcraft mix`）
· 插件跑在 wasmtime 沙箱里（燃料计量 + 64MB 内存上限 + 零 import，碰不到文件和网络）
· Rust 写的，Apache-2.0，有预编译二进制、本地 Web UI 和 Tauri 桌面端

已知缺口（不吹）：运镜光流分析、OCR 字幕样式还没做，这两项在 `.style` 里是默认值；
风格市场只有客户端没有服务端。

仓库：https://github.com/aAriospe304/vidcraft
```

---

## 5) Product Hunt（英文，短）

**Tagline**

```
Extract a video's style. Generate new videos in it — offline-first, open source.
```

**Description**

```
VidCraft turns any reference video into a portable `.style` file (rhythm, color, transitions,
composition, audio, template structure) and then generates a new video in that style from one
sentence plus your own footage. Everything video-related runs locally with FFmpeg + Rust;
AI planning is optional. 64 built-in blogger-type presets, style mixing, batch production,
WASM plugin sandbox, local web UI and a desktop app. Apache-2.0.
```

---

## 发布节奏建议

| 时间 | 动作 |
|---|---|
| D0 09:00 PT | Show HN + X thread（同时） |
| D0 12:00 PT | r/rust |
| D1 | r/VideoEditing + r/editors（换更偏工作流的开头） |
| D1–D2 | V2EX / 即刻（中文） |
| D3 | Product Hunt |
| 之后每周 | 一个 release + 一篇技术博客 |

> 关键指标不是 star 数本身，而是 **首日 star / 首周 issue 数 / README 到命令执行的转化**。
> 首日 <100 star 说明 demo 不够直观，先回去改 demo 再发第二轮。