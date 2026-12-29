# .style 文件格式规范 v1.0

`.style` 是 VidCraft 的风格定义文件格式。每个 `.style` 文件是一个 JSON 文档，编码了一段视频的完整 12 维度风格签名。

## 特性

- **极轻量：** 5-50KB，不含任何素材
- **可读：** JSON 格式，任意编辑器可打开
- **可混搭：** 多个 .style 可混合（A 色调 + B 节奏 + C 字幕）
- **可编辑：** 每个参数标注了是否可编辑
- **可分享：** 风格市场的交换单位

## Schema

完整 Schema 定义见 `vidcraft-core/src/style.rs` 中的 `StyleProfile` 结构体。

### 顶层结构

```json
{
  "style_id": "uuid",
  "style_name": "我的风格",
  "style_version": "1.0.0",
  "created_at": "2026-01-01T00:00:00Z",
  "source_video_hash": "sha256...",
  "source_video_duration_sec": 60.0,
  "blogger_type": { "primary": "A1DailyVlog", "confidence": 0.92 },
  "rhythm": { ... },
  "color": { ... },
  "camera": { ... },
  "transitions": { ... },
  "typography": { ... },
  "audio": { ... },
  "composition": { ... },
  "template": { ... },
  "mood": { ... },
  "branding": { ... },
  "platform": { ... },
  "meta": { ... }
}
```

### 12 维度

| 维度 | 字段 | 说明 |
|------|------|------|
| 博主类型 | `blogger_type` | 自动检测的 64 类博主类型 |
| 节奏 | `rhythm` | 平均镜头时长、切镜频率、节奏模式 |
| 色调 | `color` | 色温、饱和度、主导色、LUT 描述 |
| 运镜 | `camera` | 运镜类型分布、抖动幅度、景别分布 |
| 转场 | `transitions` | 转场类型分布、时长、节奏 |
| 文字 | `typography` | 字体/颜色/动画/位置/密度 |
| 音频 | `audio` | BGM 风格/BPM/音量、人声配置 |
| 构图 | `composition` | 比例、构图法则、主体位置 |
| 模板 | `template` | 模板结构、动画触发规则（量产类） |
| 情绪 | `mood` | 整体情绪、情绪曲线、能量水平 |
| 品牌 | `branding` | logo/水印/口头禅/片头片尾 |
| 平台 | `platform` | 原生比例、安全区域 |

### 各维度的提取来源

| 维度 | 离线自动提取 | 需 LLM | 备注 |
|---|:--:|:--:|---|
| rhythm / color / transitions / composition / audio / template | ✅ | | 纯本地分析 |
| camera（运镜分布） | ✅ | | 帧间块匹配实测：静止/摇镜/手持占比 + 抖动；景别分布仍由构图推断 |
| typography（位置/字号/密度） | ✅ | | 时序边缘带聚类实测字幕区域（区域检测，非 OCR 识别文字） |
| branding（Logo 位置/配色） | | ✅（规划中） | 未提取时为默认值，confidence 0 |
| blogger_type / mood | | ✅ | LLM 融合时填充；离线时为默认值 |
| platform | | | 由 aspect_ratio 推导 |

### 置信度

每个维度和子参数都有 `confidence` 字段（0.0-1.0）：
- 1.0: 明确可量化
- 0.7-0.9: 高置信度推断
- 0.4-0.6: 中等置信度
- <0.4: 低置信度，生成时使用默认值

### 可编辑标记

`meta.editable_params` 和 `meta.locked_params` 标注了哪些参数用户可以在 UI 中调整。

## 版本

当前版本：`1.0.0`。未来可能增加新维度或调整现有字段。