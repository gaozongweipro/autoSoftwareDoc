---
title: 软著自动生成系统 - 界面设计文档索引
tags: [软著, UI设计, 索引]
created: 2026-04-26
updated: 2026-04-26
version: "1.0"
---

# 软著自动生成系统 - 界面设计文档索引

> 面向前端开发Agent，按界面拆分的完整UI设计规范。
> 技术栈：Vue 3 + TypeScript + Element Plus

---

## 文档结构

| 序号 | 文件 | 界面 | 路由 | 组件 |
|------|------|------|------|------|
| 00 | [全局规范](00_全局规范.md) | 布局结构、设计参数、主题、路由、状态管理 | - | 多组件 |
| 01 | [主控制台](01_主控制台.md) | 输入、执行过程Timeline、结果、历史记录 | / | MainDashboard.vue |
| 02 | [设置-基本信息](02_设置_基本信息.md) | 著作权人、银行信息、产出目录 | /settings/basic | BasicSettings.vue |
| 03 | [设置-模板配置](03_设置_模板配置.md) | 模板上传、解析、验证 | /settings/templates | TemplateSettings.vue |
| 04 | [设置-AI Agent配置](04_设置_AI_Agent配置.md) | API服务、模型选择、连接测试 | /settings/ai | AISettings.vue |
| 05 | [设置-备注信息](05_设置_备注信息.md) | 补充要求文本域 | /settings/notes | NotesSettings.vue |
| 06 | [设置-系统设置](06_设置_系统设置.md) | 主题、版本、数据管理 | /settings/system | SystemSettings.vue |
| 07 | [文档编辑Drawer](07_文档编辑Drawer.md) | Markdown编辑器 + 实时预览 | (Drawer) | DocumentEditDrawer.vue |
| 08 | [图片预览Drawer](08_图片预览Drawer.md) | 图片缩放、拖拽、下载 | (Drawer) | ImagePreviewDrawer.vue |
| 09 | [预览页面](09_预览页面.md) | 独立HTML演示界面 | (新窗口) | 动态生成 |

---

## 使用说明

1. Agent 开发时，先阅读 `00_全局规范.md` 了解整体布局和共享规范
2. 按界面序号依次开发各页面
3. 每个界面文档包含：布局线框图、组件清单、交互行为、API接口需求
4. 所有API接口汇总见各界面文档的"API接口需求"章节

---

> 本文档为软著自动生成系统界面设计文档索引 v1.0，最后更新：2026-04-26
