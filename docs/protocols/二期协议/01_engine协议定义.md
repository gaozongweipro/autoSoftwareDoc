# 软著自动生成系统 - Python Engine 协议定义

> 版本：v1.0
> 创建：2026-04-28
> 状态：草稿（二期开发前冻结）

---

## 一、概述

Python engine 是本系统的核心执行层，负责：

1. 接收来自 Tauri 后端的任务指令
2. 调用 LLM API 生成分析内容
3. 解析并填充 DOCX 模板
4. 将产物写入输出目录
5. 输出结构化执行结果

Tauri 后端通过**子进程调用**的方式驱动 engine，通过 **stdin/stdout JSON** 通信。

---

## 二、命令入口

```bash
python engine/main.py
```

### 启动参数

| 参数 | 类型 | 必填 | 说明 |
|------|------|------|------|
| `--input` | string（文件路径） | ✅ | 输入参数 JSON 文件路径 |
| `--output` | string（目录路径） | ✅ | 输出根目录（`outputs/{task_id}/`） |
| `--log` | string（文件路径） | 否 | 日志输出路径，默认输出到 stdout |
| `--dry-run` | flag | 否 | 空运行模式，不调用 LLM，用于验证参数和模板 |

### 示例

```bash
python engine/main.py \
  --input "C:/workspace/outputs/task_001/meta/input.json" \
  --output "C:/workspace/outputs/task_001" \
  --log "C:/workspace/outputs/task_001/meta/engine.log"
```

---

## 三、输入参数 JSON（input.json）

### 结构定义

```json
{
  "task_id": "string",
  "software_title": "string",
  "software_version": "string",
  "software_brief": "string",
  "applicant": "string",
  "developer": "string",
  "llm": {
    "provider": "openai | openai_compatible",
    "base_url": "string",
    "api_key": "string",
    "model": "string",
    "temperature": 0.7,
    "max_tokens": 4096,
    "timeout": 120
  },
  "templates": [
    {
      "template_id": "string",
      "template_path": "string",
      "template_type": "functional_spec | arch_design | user_manual | other",
      "output_filename": "string"
    }
  ],
  "stages": ["analysis", "fill", "export"],
  "options": {
    "retry_count": 3,
    "retry_delay": 5,
    "concurrent": false
  }
}
```

### 字段说明

| 字段 | 类型 | 必填 | 说明 |
|------|------|------|------|
| `task_id` | string | ✅ | 任务唯一 ID，格式 `task_YYYYMMDD_HHMMSS_xxx` |
| `software_title` | string | ✅ | 软件名称，用于生成 |
| `software_version` | string | ✅ | 软件版本号，如 `V1.0` |
| `software_brief` | string | 否 | 软件简介，可选补充给 LLM |
| `applicant` | string | ✅ | 著作权人（单位或个人） |
| `developer` | string | ✅ | 开发者 |
| `llm.provider` | string | ✅ | `openai` 或 `openai_compatible` |
| `llm.base_url` | string | ✅ | API 基础 URL |
| `llm.api_key` | string | ✅ | API 密钥 |
| `llm.model` | string | ✅ | 模型名称，如 `gpt-4o` |
| `llm.temperature` | float | 否 | 生成温度，默认 `0.7` |
| `llm.max_tokens` | int | 否 | 最大 token 数，默认 `4096` |
| `llm.timeout` | int | 否 | 请求超时秒数，默认 `120` |
| `templates` | array | ✅ | 要填充的模板列表，至少 1 个 |
| `stages` | array | 否 | 执行阶段，默认全部：`["analysis","fill","export"]` |
| `options.retry_count` | int | 否 | LLM 调用失败重试次数，默认 `3` |
| `options.retry_delay` | int | 否 | 重试等待秒数，默认 `5` |

---

## 四、输出结果 JSON（result.json）

执行完成后写入 `outputs/{task_id}/meta/result.json`，同时向 stdout 输出最终 JSON。

### 成功结构

```json
{
  "task_id": "string",
  "status": "success",
  "started_at": "ISO8601",
  "finished_at": "ISO8601",
  "duration_seconds": 42,
  "stages": {
    "analysis": {
      "status": "success",
      "files": [
        "outputs/task_001/analysis/functional_analysis.md",
        "outputs/task_001/analysis/arch_analysis.md",
        "outputs/task_001/analysis/page_analysis.md"
      ]
    },
    "fill": {
      "status": "success",
      "files": [
        "outputs/task_001/documents/功能说明书_filled.docx"
      ]
    },
    "export": {
      "status": "success",
      "files": [
        "outputs/task_001/documents/功能说明书_final.docx"
      ]
    }
  },
  "artifacts": [
    {
      "type": "analysis_doc",
      "label": "功能分析文档",
      "path": "outputs/task_001/analysis/functional_analysis.md"
    },
    {
      "type": "docx",
      "label": "功能说明书（正式版）",
      "path": "outputs/task_001/documents/功能说明书_final.docx"
    }
  ]
}
```

### 失败结构

```json
{
  "task_id": "string",
  "status": "failed",
  "started_at": "ISO8601",
  "finished_at": "ISO8601",
  "duration_seconds": 10,
  "error": {
    "code": "ERR_LLM_TIMEOUT",
    "message": "LLM 请求超时，已重试 3 次",
    "stage": "analysis",
    "recoverable": true,
    "suggestion": "检查网络连接或增大 timeout 参数"
  },
  "stages": {
    "analysis": {
      "status": "failed",
      "files": []
    }
  }
}
```

---

## 五、错误码表

| 错误码 | 分类 | 可恢复 | 说明 |
|--------|------|--------|------|
| `ERR_INPUT_INVALID` | 参数 | ❌ | 输入 JSON 格式错误或必填字段缺失 |
| `ERR_TEMPLATE_NOT_FOUND` | 模板 | ❌ | 指定模板文件不存在 |
| `ERR_TEMPLATE_PARSE_FAILED` | 模板 | ❌ | 模板解析失败（占位符格式错误等） |
| `ERR_LLM_AUTH` | LLM | ❌ | API Key 无效或权限不足 |
| `ERR_LLM_TIMEOUT` | LLM | ✅ | LLM 请求超时 |
| `ERR_LLM_RATE_LIMIT` | LLM | ✅ | API 请求频率限制 |
| `ERR_LLM_RESPONSE_INVALID` | LLM | ✅ | LLM 返回格式无法解析 |
| `ERR_OUTPUT_WRITE` | 输出 | ✅ | 写入输出文件失败（权限/磁盘等） |
| `ERR_DOCX_FILL_FAILED` | 文档 | ❌ | DOCX 模板填充失败 |
| `ERR_UNKNOWN` | 其他 | ❌ | 未知错误 |

---

## 六、进度上报协议（stdout 流）

engine 执行过程中通过 stdout 实时输出进度 JSON 行（JSON Lines 格式），供 Tauri 后端解析并更新 UI：

```jsonl
{"type":"progress","stage":"analysis","step":"functional","percent":20,"message":"正在生成功能设计分析..."}
{"type":"progress","stage":"analysis","step":"arch","percent":40,"message":"正在生成架构设计分析..."}
{"type":"progress","stage":"analysis","step":"page","percent":60,"message":"正在生成页面设计分析..."}
{"type":"progress","stage":"fill","step":"template_fill","percent":80,"message":"正在填充模板..."}
{"type":"progress","stage":"export","step":"finalize","percent":95,"message":"正在导出文档..."}
{"type":"result","data":{...}}
```

### 进度事件字段

| 字段 | 类型 | 说明 |
|------|------|------|
| `type` | string | `progress`（进度）或 `result`（最终结果） |
| `stage` | string | 当前阶段：`analysis`/`fill`/`export` |
| `step` | string | 当前步骤名称 |
| `percent` | int | 总体进度百分比（0-100） |
| `message` | string | 用户可见的进度描述 |

---

## 七、Tauri 后端调用约定

```rust
// Tauri 命令层伪代码示意
let child = Command::new("python")
    .arg("engine/main.py")
    .arg("--input").arg(&input_path)
    .arg("--output").arg(&output_dir)
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()?;

// 逐行读取 stdout 解析进度/结果
for line in child.stdout.lines() {
    let event: EngineEvent = serde_json::from_str(&line?)?;
    // 发送到前端更新 UI
    app_handle.emit("engine:progress", &event)?;
}
```

---

## 八、变更记录

| 版本 | 日期 | 说明 |
|------|------|------|
| v1.0 | 2026-04-28 | 初版，P2 准备阶段定稿 |
