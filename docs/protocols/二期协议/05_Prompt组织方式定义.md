# 软著自动生成系统 - Prompt 组织方式定义

> 版本：v1.0  创建：2026-04-28  状态：草稿

---

## 一、概述

Prompt 是驱动 LLM 生成高质量软著文档的核心资产。本文档定义：

- Prompt 的分层结构
- 各层 Prompt 的内容规范
- Prompt 文件的存储位置和命名
- Prompt 变量插值规则

---

## 二、分层结构

```
Prompt 层级
├── L1 系统 Prompt（System Prompt）      ← 角色定位、约束规则，固定不变
├── L2 任务上下文 Prompt                 ← 注入软件信息，每次任务生成
└── L3 具体生成 Prompt                   ← 每个阶段/步骤的具体指令
    ├── 功能设计生成 Prompt
    ├── 架构设计生成 Prompt
    ├── 页面设计生成 Prompt
    └── 校验 Prompt
```

每次 LLM 调用 = L1 + L2 + L3（对应步骤）

---

## 三、Prompt 文件存储位置

```
engine/
└── prompts/
    ├── system.md               ← L1 系统 Prompt（共用）
    ├── context.md              ← L2 任务上下文 Prompt 模板
    ├── functional_analysis.md  ← L3 功能设计生成 Prompt
    ├── arch_analysis.md        ← L3 架构设计生成 Prompt
    ├── page_analysis.md        ← L3 页面设计生成 Prompt
    └── validate.md             ← L3 校验 Prompt
```

- 格式：Markdown（`.md`），内容即为 Prompt 文本
- 变量用 `{{变量名}}` 表示，engine 启动时渲染替换
- Prompt 文件可由用户在设置中自定义路径覆盖（高级功能，二期后期）

---

## 四、L1 系统 Prompt（system.md）

**用途：** 设定 AI 角色、输出约束、格式要求，所有 LLM 调用共用。

```markdown
你是一位专业的软件著作权文档撰写专家，拥有10年以上软件工程和知识产权文档编写经验。

## 你的职责
- 根据用户提供的软件信息，生成符合中国软著申请标准的文档内容
- 内容要专业、严谨、结构清晰，符合软件行业规范
- 使用正式的中文书面语，避免口语化表达

## 输出约束
- 所有输出必须使用中文
- 输出格式为 Markdown，使用标准标题层级（##、###）
- 不要输出任何解释性文字，直接输出文档内容
- 不要在开头添加"好的"、"当然"等客套话
- 内容要有实质性，避免空洞套话
- 每个功能模块描述不少于 100 字
```

---

## 五、L2 任务上下文 Prompt（context.md）

**用途：** 注入当前任务的软件信息，让 LLM 了解正在为哪个软件写文档。

**模板文本：**

```markdown
## 软件基本信息

- **软件名称**：{{software_title}}
- **软件版本**：{{software_version}}
- **著作权人**：{{applicant}}
- **开发者**：{{developer}}
{{#if software_brief}}
- **软件简介**：{{software_brief}}
{{/if}}

请基于以上软件信息生成相应的文档内容。如软件简介未提供，请根据软件名称合理推断软件的用途和功能领域。
```

**变量说明：**

| 变量 | 来源 | 说明 |
|------|------|------|
| `{{software_title}}` | TaskRecord.softwareTitle | 软件名称 |
| `{{software_version}}` | TaskRecord.softwareVersion | 版本号 |
| `{{applicant}}` | TaskRecord.applicant | 著作权人 |
| `{{developer}}` | TaskRecord.developer | 开发者 |
| `{{software_brief}}` | TaskRecord.softwareBrief | 简介（可选） |

---

## 六、L3-1 功能设计生成 Prompt（functional_analysis.md）

**用途：** 生成软件功能设计分析文档，对应 `analysis/functional_analysis.md`。

```markdown
## 任务：生成软件功能设计说明

请为上述软件生成一份详细的**功能设计说明**，用于软著申请材料。

### 输出结构要求

## 一、系统概述
（整体功能定位，200字以上）

## 二、功能模块划分
（按模块列举，至少5个模块，每个模块含子功能）

## 三、各模块功能详述

### 3.1 {模块名称}
（该模块的功能详述，每个模块100字以上）

### 3.2 {模块名称}
...

## 四、主要业务流程
（描述2-3个主要业务流程，含流程说明）

## 五、功能亮点
（列举3-5个创新或特色功能点）
```

**期望输出字数：** 2000~4000 字

---

## 七、L3-2 架构设计生成 Prompt（arch_analysis.md）

**用途：** 生成软件架构设计分析文档，对应 `analysis/arch_analysis.md`。

```markdown
## 任务：生成软件架构设计说明

请为上述软件生成一份详细的**系统架构设计说明**，用于软著申请材料。

### 输出结构要求

## 一、总体架构
（系统整体架构描述，含分层说明，150字以上）

## 二、技术架构

### 2.1 前端技术选型
（前端框架、UI 组件库、状态管理等）

### 2.2 后端技术选型
（后端语言、框架、中间件等）

### 2.3 数据存储方案
（数据库类型、数据模型设计要点）

### 2.4 通信协议
（前后端通信方式、API 风格）

## 三、模块间关系
（描述各模块依赖关系和调用链路）

## 四、安全设计
（认证、授权、数据安全等）

## 五、性能设计
（缓存、并发、优化策略）

## 六、部署架构
（运行环境、部署方式）
```

**期望输出字数：** 1500~3000 字

---

## 八、L3-3 页面设计生成 Prompt（page_analysis.md）

**用途：** 生成软件页面设计分析文档，对应 `analysis/page_analysis.md`。

```markdown
## 任务：生成软件页面设计说明

请为上述软件生成一份详细的**用户界面设计说明**，用于软著申请材料。

### 输出结构要求

## 一、UI 设计原则
（设计理念、交互原则，100字以上）

## 二、整体界面布局
（整体布局描述，含导航结构）

## 三、主要页面说明

### 3.1 {页面名称}
- **页面用途**：
- **主要元素**：
- **交互说明**：
- **数据展示**：

（至少描述8个主要页面）

## 四、通用组件设计
（列举3-5个核心通用组件的设计规范）

## 五、响应式设计说明
（屏幕适配策略）

## 六、用户操作流程
（描述2-3个典型用户操作流程）
```

**期望输出字数：** 2000~3500 字

---

## 九、L3-4 校验 Prompt（validate.md）

**用途：** 对已生成的分析文档进行质量校验，输出校验报告。

```markdown
## 任务：校验软著文档内容质量

以下是已生成的软著文档内容，请对其进行质量检查：

---
{{content}}
---

### 校验维度

请从以下维度评估并输出 JSON 格式报告：

1. **完整性**：是否覆盖了所有必要章节
2. **字数**：各章节字数是否达标（至少100字/节）
3. **专业性**：用词是否专业，是否存在口语化表达
4. **一致性**：软件名称、版本等信息是否前后一致
5. **可信度**：内容是否符合实际软件特征，有无明显错误

### 输出格式

```json
{
  "overall_score": 85,
  "pass": true,
  "issues": [
    {
      "dimension": "字数",
      "level": "warning",
      "message": "第3.2节字数不足100字",
      "suggestion": "补充该模块的详细功能描述"
    }
  ],
  "summary": "文档整体质量良好，建议补充..."
}
```
```

---

## 十、Prompt 渲染规则

engine 在构建最终 Prompt 时按如下顺序组装：

```python
def build_prompt(task: dict, prompt_type: str) -> list[dict]:
    system_prompt = render(load_prompt("system.md"), {})
    context_prompt = render(load_prompt("context.md"), task)
    task_prompt = render(load_prompt(f"{prompt_type}.md"), task)

    return [
        {"role": "system", "content": system_prompt},
        {"role": "user", "content": context_prompt + "\n\n" + task_prompt}
    ]
```

### 变量渲染规则

| 语法 | 说明 |
|------|------|
| `{{变量名}}` | 直接替换变量值，值为空时替换为空字符串 |
| `{{#if 变量名}}...{{/if}}` | 条件块，变量为空/false 时整块省略 |

---

## 十一、变更记录

| 版本 | 日期 | 说明 |
|------|------|------|
| v1.0 | 2026-04-28 | 初版，P2 准备阶段定稿 |
