# VidCraft launch checklist（10k ⭐ 的现实路径）

代码与仓库门面已经就绪：双语 README、CI、Release 二进制、架构图、真实截图、插件沙箱、
issue 模板与 5 个 roadmap issue。**但 10k star 不是靠代码本身达成的，靠的是发布与传播。**
这份清单按"先能跑 → 再可信 → 再传播"排序。

## 0. 发布前必须补的 3 件事（可信度）

- [ ] **30–60 秒 demo 视频/GIF**（issue #4）：真实素材 → 提取风格 → 一句话生成 → 成片对比。
      没有 demo 的项目在 HN/Reddit 基本活不过首屏。
- [ ] **一张对比图**：原视频 vs 生成视频的并排帧（色调/节奏一致性能一眼看出）。
- [ ] **Release 二进制三平台齐全**（macOS job 若持续被取消，重跑或去掉该目标并写清楚）。

## 1. 首日（决定 GitHub Trending 是否触发）

| 渠道 | 内容 | 注意 |
|---|---|---|
| Show HN | 标题格式：`Show HN: VidCraft – extract a video's style, generate new videos from one sentence` | 工作日 08:00–10:00 PT 发布；正文第一段讲清"为什么"，附 demo GIF |
| r/rust | 侧重 Rust 架构：11 crate workspace、wasmtime 沙箱、FFmpeg 无绑定调用 | 别贴营销词，讲设计取舍 |
| r/VideoEditing + r/editors | 侧重工作流：把喜欢的博主视频变成可复用 `.style` | 明确说明不内置素材/AI Key |
| X/Twitter | 8 条 thread：问题 → demo → .style 设计 → 64 类矩阵 → 插件沙箱 → 路线图 | 首条带 GIF，@rustlang 相关账号 |
| Lobsters | 同 Show HN 文案 | 需要账号权重 |

> 首日目标：GitHub 上 300–800 star。Trending 榜（Rust 语言页）通常在 24–48h 内决定。

## 2. 首周

- [ ] Product Hunt（周二/周三上线，配 3 张图 + 60 字说明）
- [ ] Rust Weekly / This Week in Rust 投稿（PR 到对应仓库的 draft 文件）
- [ ] awesome-rust / awesome-video 类清单 PR
- [ ] 中文渠道：V2EX（分享创造节点）、即刻、少数派、B 站 3 分钟演示、小红书图文
- [ ] 回复所有 issue/PR < 24h（新项目最影响 star 转化的指标）

## 3. 首月（留存）

- [ ] 发布 3–5 个真实 `.style`（美食/旅行/数码/量产模板）到 `styles/community/`
- [ ] 写 2 篇技术博客：①`.style` 为什么是 JSON ②wasmtime 插件沙箱设计
- [ ] 每周一个 release（v0.1.1 …），CHANGELOG 保持更新
- [ ] 把"good first issue"维持在 5 个以上（当前 2 个）
- [ ] 建立 Discussions 分类：Show your .style / Ideas / Q&A

## 4. 转化优化（影响 star → 使用率）

- [ ] README 首屏 3 秒内说清"输入什么、输出什么"
- [ ] `cargo install vidcraft-cli` 可用（或 release 二进制一键脚本）
- [ ] 提供 5 个可直接跑的示例命令（含样例视频下载链接）
- [ ] Windows 用户优先（目标用户以 Windows 剪辑为主），确保 `ffmpeg` 检测给出可操作提示

## 5. 不要做的事

- 不要买 star / 刷榜单（GitHub 会降权，且社区能看出来）
- 不要在 README 写未实现的能力（本仓库已把 CONFIG.md 的离线清单改成真实状态）
- 不要一次性发五个渠道同一时间（会被判为 spam），按上表顺序错开 1–2 天