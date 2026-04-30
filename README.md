# 软著自动生成系统

基于 `Tauri + Vue 3 + Pinia + Python Engine` 的桌面应用，用于本地生成软著申请相关文档。

## 当前状态

- 当前版本已完成桌面壳、设置持久化、历史记录、任务管理和二期主链路接入
- 已打通的二期 MVP 链路：`项目分析 -> 演示页面/图示产物 -> 模板填充 -> 预览页 -> 打包导出`
- 三期已开始推进，当前已补齐“配置整体导入导出、执行感知增强、交付打包清单、演示页面截图、统计报表”能力
- 当前为基础版能力但仍可继续增强：演示 HTML/模拟数据、图示产物和截图质量

## 目录结构

- `src/`：Vue 3 前端界面与状态管理
- `src-tauri/`：Tauri 桌面壳、SQLite、本地系统能力、Python 引擎启动
- `engine/`：Python 本地执行引擎和 Prompt 模板
- `docs/protocols/`：二期输入输出协议与结构设计文档
- `docs/planning/`：开发阶段、待解决问题和功能结构记录
- `docs/design/`：界面设计文档与设计资料
- `docs/requirements/`：需求和完善版方案文档

## 当前能力

### 首页工作台

- 顶部导航：设置、历史记录
- 左侧基础配置：输出目录、模板状态、Agent 状态、项目类型
- 顶部操作区：项目名称输入、开始生成、暂停、取消
- 中部执行区：阶段步骤条、总进度、实时日志、执行控制台
- 底部结果区：项目链接、项目生成文档目录、一键打包

### 设置中心

- 基本信息配置
- 模板导入与管理
- AI / Agent 配置与连接测试
- 备注信息保存
- 系统设置与运行诊断
- 配置整体导入导出

### 历史记录

- 历史任务列表
- 排序、筛选、删除确认
- 失败任务高亮
- 从历史任务回填到主控制台

### 本地引擎

- 生成 `meta/input.json`
- 分析阶段输出功能/架构/页面分析文档
- 图示阶段优先通过 Edge/Chrome headless 捕获演示页面截图，失败时降级生成 SVG 示意图
- 使用 `python-docx` 进行 DOCX 模板填充
- 导出阶段生成聚合预览页、文档编辑清单和生成统计报告
- 输出 `meta/result.json`
- 通过 Tauri 事件向前端推送进度、结果和错误

## 桌面窗口规格

- 默认窗口：`1480 × 960`
- 最小窗口：`1366 × 768`

## 运行要求

### 前端与桌面壳

需要本机具备：

- Node.js
- Rust 工具链
- Tauri 2 编译环境
- Windows 下可用的 C++ Build Tools / Windows SDK

### Python 引擎

如果需要在桌面模式下执行真实生成链路，还需要：

- Python 3 可执行环境
- 安装 `engine/requirements.txt` 中依赖
- 应用内“设置 -> 系统设置”可查看 Python/依赖诊断并复制安装命令

安装依赖示例：

```powershell
py -3 -m pip install -r engine/requirements.txt
```

## 本地启动

1. 安装前端依赖

```powershell
npm install
```

2. 浏览器调试模式启动

```powershell
npm run dev
```

说明：

- 浏览器模式不依赖 Tauri 原生环境
- 浏览器模式使用 `localStorage` 模拟设置、任务和历史记录
- 浏览器模式的引擎执行为前端模拟流程，不调用真实 Python Engine

3. 桌面模式启动

```powershell
npm run tauri:dev
```

说明：

- 桌面模式使用 SQLite 持久化设置和任务
- 若未检测到可执行 Python 3，首页会禁止启动真实生成任务
- 桌面模式下会通过 `run_engine` 调起 `engine/main.py`

4. 生产构建

```powershell
npm run tauri:build
```

## 常用脚本

- `npm run dev`：浏览器调试模式
- `npm run build`：前端类型检查和打包
- `npm run tauri:dev`：桌面开发模式
- `npm run tauri:build`：桌面生产构建

## 当前已知说明

- 模板管理已支持 DOCX 占位符解析、映射预览和人工修正
- 系统设置已支持导出/导入 JSON 配置包，便于迁移基础配置与模板元数据
- 一键打包已支持真实压缩输出目录内容，并会生成规范压缩包名与 `交付清单.md`
- 项目链接在真实桌面模式下是否可直接打开，取决于当前任务是否产生了 `previewUrl`
- 执行控制台当前显示的是任务阶段推导日志，不是独立后端终端流

## 相关文档

- [开发进度.md](./docs/planning/开发进度.md)
- [待解决问题.md](./docs/planning/待解决问题.md)
- [系统功能结构关系图.md](./docs/planning/系统功能结构关系图.md)
- [软著自动生成系统_完善版.md](./docs/requirements/软著自动生成系统_完善版.md)
