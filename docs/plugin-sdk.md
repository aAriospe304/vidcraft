# VidCraft Plugin SDK（WASM 插件开发指南）

VidCraft 插件是 **core wasm 模块**（无 WASI、无任何 import），在 wasmtime 沙箱中执行。

## 沙箱限制

| 限制 | 值 |
|------|-----|
| 燃料（fuel） | 10,000,000 / 次调用（超限即 trap） |
| 内存 | 64 MB（StoreLimits） |
| 导入 | 0 个（插件无法访问文件系统、网络） |

## ABI

插件需要导出：

| 导出 | 签名 | 说明 |
|------|------|------|
| `memory` | linear memory | 插件的线性内存 |
| `vidcraft_alloc` | `(i32) -> i32` | 分配 `n` 字节，返回指针 |
| `vidcraft_process` | `(i32, i32) -> i64` | 输入 `(ptr, len)`，返回 `(out_ptr << 32) \| out_len` |

输入/输出都是 UTF-8 文本（通常为 JSON）。

## 最小示例（WAT）

```wat
(module
  (memory (export "memory") 1)
  (global $bump (mut i32) (i32.const 1024))
  (func $alloc (param $size i32) (result i32) ...)
  (func (export "vidcraft_alloc") (param $size i32) (result i32) ...)
  (func (export "vidcraft_process") (param $ptr i32) (param $len i32) (result i64) ...)
)
```

完整示例见 `plugins/example-text-suffix/text-suffix.wat`（把输入原样复制并追加 ` [wasm]`）。

## 安装与执行

```bash
# 安装（.wat 会先编译为 wasm；.wasm 直接校验）
vidcraft plugin install plugins/example-text-suffix/text-suffix.wat

# 列出
vidcraft plugin list

# 执行（沙箱内变换输入文本）
vidcraft plugin run text-suffix '{"hello":1}'
# → {"hello":1} [wasm]
```

## 五种插件类型

`PluginMeta.plugin_type` 取值：`style_analyzer` / `animation` / `transition` / `export` / `material_source`。

> 当前 `execute` 是通用的文本变换 ABI（输入 JSON → 输出 JSON），用于动画参数修正、
> 导出配置变换等。更细的按类型接口在后续迭代扩展。
