# 软著自动生成系统 - 开发问题记录

> 记录开发过程中遇到的常见问题和解决方法
> 最后验证：2026-04-28 `npx vue-tsc --noEmit` 零错误通过

---

## 问题列表

### 001 - 浏览器调试模式下 Tauri API 不可用

**问题描述：**
在浏览器（非 Tauri 打包环境）中调用 `@tauri-apps/api` 会抛出异常，导致页面崩溃或功能无法使用。

**原因分析：**
`@tauri-apps/api` 依赖 Tauri WebView 注入的 `window.__TAURI__` 全局对象，浏览器中不存在该对象。

**解决方法：**
在 `src/tauri.ts` 中统一封装 fallback 逻辑，判断 `window.__TAURI__` 是否存在，不存在则使用 `localStorage` 模拟后端。代码示例：

```ts
const isTauri = typeof window !== 'undefined' && '__TAURI__' in window
```

**状态：** ✅ 已在一期骨架中解决

---

### 002 - TemplateRecord 类型扩展后历史数据兼容性

**问题描述：**
`TemplateRecord` 新增了 `templateType`、`remark`、`displayName` 字段后，已保存的旧数据（localStorage 或 SQLite）中没有这些字段，反序列化后为 `undefined`。

**原因分析：**
TypeScript 类型定义不能保证运行时数据完整性。

**解决方法：**
在读取数据时为新字段设置默认值：
```ts
// 兼容旧数据，确保字段存在
record.displayName = record.displayName ?? record.name
record.templateType = record.templateType ?? 'other'
record.remark = record.remark ?? ''
```
或在 `stores/settings.ts` 的 `hydrate` 中做数据迁移。

**状态：** ✅ 已在模板配置增强中考虑（使用 `??` 默认值）

---

### 003 - 路由守卫 `onBeforeRouteLeave` 与异步确认框

**问题描述：**
Vue Router 的 `onBeforeRouteLeave` 守卫中调用 `ElMessageBox.confirm`（返回 Promise），需要正确处理 async/await 和 `next()` 调用顺序。

**原因分析：**
Vue Router v4 的导航守卫通过返回值控制（`return false` = 拦截，`return true` 或无返回值 = 放行），而 Element Plus 的确认框是异步的。

**解决方法：**
```ts
import { onBeforeRouteLeave } from 'vue-router'
import { ElMessageBox } from 'element-plus'

onBeforeRouteLeave(async () => {
  if (!isDirty.value) return true
  try {
    await ElMessageBox.confirm('当前有未保存的修改，确定离开吗？', '提示', {
      confirmButtonText: '离开',
      cancelButtonText: '取消',
      type: 'warning'
    })
    return true  // 确认离开
  } catch {
    return false  // 取消 = 阻止导航
  }
})
```

**状态：** ✅ 已在设置体验增强中实现

---

### 004 - Element Plus 表格行样式动态添加

**问题描述：**
希望对 `failed` 状态的历史任务行添加红色背景高亮，但 `el-table` 的 `:row-class-name` 属性需要特定写法。

**原因分析：**
`:row-class-name` 接受一个函数或字符串，函数参数为 `{ row, rowIndex }`。

**解决方法：**
```vue
<el-table :row-class-name="getRowClass">
```
```ts
function getRowClass({ row }: { row: TaskRecord }) {
  return row.status === 'failed' ? 'row-failed' : ''
}
```
```css
:deep(.row-failed) {
  --el-table-tr-bg-color: var(--el-color-danger-light-9);
}
```

**状态：** ✅ 已在历史记录增强中实现

---

### 005 - tauri:dev 报错 `glob pattern ../engine/** path not found`

**问题描述：**
运行 `npm run tauri:dev` 时构建脚本报错：
```
glob pattern ../engine/** path not found or didn't match any files.
```

**原因分析：**
`tauri.conf.json` 的 `bundle.resources` 配置为 `["../engine/**"]`，Tauri 的 `tauri-build` 要求每个 glob 模式必须至少匹配一个文件。`**` 模式只匹配子目录层级，当 `engine/` 目录下没有子目录时（只有根目录直接文件），匹配失败并报错。

**解决方法：**
将 `tauri.conf.json` 中的 resources 改为 `*`（匹配根目录所有文件）：
```json
"resources": ["../engine/*"]
```
若将来 engine 有子目录需要一并打包，再追加 `"../engine/**/*"` 条目（注意不能用空目录）。

**状态：** ✅ 已修复（2026-04-28）

---

### 006 - tauri:dev 报错 `` `icons/icon.ico` not found ``

**问题描述：**
修复 glob 问题后继续构建，出现新错误：
```
`icons/icon.ico` not found; required for generating a Windows Resource file during tauri-build
```

**原因分析：**
项目 `src-tauri/icons/` 目录不存在，Tauri 在 Windows 平台构建时必须有 `icon.ico` 才能生成资源文件（`.rc`）。

**解决方法：**
1. 用 PowerShell 的 `System.Drawing` 生成一个有效的 PNG 源图标（1024×1024）：
```powershell
Add-Type -AssemblyName System.Drawing
$bmp = New-Object System.Drawing.Bitmap(1024, 1024)
# ...绘制图标内容...
$bmp.Save(".\app-icon.png", [System.Drawing.Imaging.ImageFormat]::Png)
```
2. 再用 Tauri CLI 批量生成所有格式图标：
```bash
npx @tauri-apps/cli icon ./app-icon.png
```
这会在 `src-tauri/icons/` 下生成 `icon.ico`、`icon.icns`、各尺寸 PNG 等。

**注意：** 直接复制 AI 生成的图片文件可能格式不标准（PNG signature 无效），必须用工具重新保存为标准 PNG 格式后再使用。

**状态：** ✅ 已修复（2026-04-28）

---

### 007 - 开发态启动生成时报错 `python: can't open file ... src-tauri\target\debug\engine\main.py`

**问题描述：**
在 `tauri dev` 模式下点击“开始生成”，任务直接失败，错误类似：
```text
引擎退出码: exit code: 2；python: can't open file '...\src-tauri\target\debug\engine\main.py'
```

**原因分析：**
Rust 侧初始化 `engine_entry` 时优先使用了 `std::env::current_dir()` 推导 `engine/main.py`。但 `tauri dev` 启动的桌面进程当前目录并不稳定，可能落在 `src-tauri\target\debug\`，从而拼出不存在的路径。

**解决方法：**
改为多级探测 `engine/main.py`，按下面顺序查找首个存在的路径：
1. `CARGO_MANIFEST_DIR/../engine/main.py`
2. `current_exe().parent()/_up_/engine/main.py`
3. `current_exe().parent()/engine/main.py`
4. `current_dir()/engine/main.py`
5. Tauri `Resource` 目录中的 `engine/main.py`

对应修复点位于 `src-tauri/src/main.rs` 的 `resolve_engine_entry()`。

**状态：** ✅ 已修复（2026-04-29）

---

### 008 - 应用重启后任务仍显示执行中但没有进度回传

**问题描述：**
如果应用在任务执行过程中被关闭或异常退出，SQLite 中的任务状态可能仍停留在 `running` 或 `pending`。重新打开应用后，前端会继续展示执行中，但当前进程内已经没有对应的 Python engine 子进程，用户会误以为系统卡住。

**原因分析：**
任务状态持久化到了数据库，但引擎进程 PID 只存在于当前应用进程内存的 `active_processes`。应用重启后该映射为空，原任务无法继续接收进度事件。

**解决方法：**
启动构建 `BootstrapPayload` 时检查历史任务：如果任务状态是 `running/pending`，但 `active_processes` 中不存在对应任务 ID，则自动标记为 `stopped`，并在当前阶段节点写入中断原因。前端加载该任务时恢复一条可见日志，提示用户可通过重试继续生成。

**状态：** ✅ 已修复（2026-04-29）

---
