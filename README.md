# 软著自动生成系统

一期实现采用以下结构：

- `src-tauri/`：桌面壳、SQLite、本地任务模拟和系统能力
- `src/`：Vue 3 前端界面
- `engine/`：Python 本地执行引擎入口

## 一期能力

- 主控制台
- 设置中心
- 历史记录
- SQLite 本地持久化
- Tauri 命令调用
- Python 引擎探测与降级模拟执行

## 本地启动

1. 安装 Node.js、Rust 工具链
2. 在项目根目录执行 `npm install`
3. 如果本机具备 Tauri 编译环境，执行 `npm run tauri:dev`
4. 如果当前机器缺少 Windows 原生编译链，可先执行 `npm run dev` 用浏览器调试模式验证一期交互

## 说明

- 当前环境若没有可用 Python，应用会自动使用一期内置模拟执行
- 当前环境若没有可用 Tauri 编译链，前端会自动退回浏览器调试模式，使用 `localStorage` 模拟本地存储与任务执行
- 二期会接入真实 Agent 调用、模板解析和 DOCX 输出
