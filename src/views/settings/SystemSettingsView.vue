<script setup lang="ts">
import { computed, ref } from 'vue'
import { ElMessage } from 'element-plus'

import { useSettingsStore } from '@/stores/settings'

const settingsStore = useSettingsStore()
const refreshing = ref(false)
const exporting = ref(false)
const importing = ref(false)

const runtime = computed(() => settingsStore.runtime)
const isBrowserMock = computed(() => runtime.value?.engineEntry === 'browser-mock')
const missingModules = computed(() => runtime.value?.missingPythonModules ?? [])
const hasInstallCommand = computed(() => Boolean(runtime.value?.installCommand))

async function handleSave() {
  await settingsStore.saveSystem()
  ElMessage.success('系统设置已保存')
}

async function handleRefreshRuntime() {
  try {
    refreshing.value = true
    await settingsStore.refreshRuntime()
    ElMessage.success('运行时诊断已刷新')
  } catch (error) {
    ElMessage.error(`运行时诊断刷新失败：${String(error)}`)
  } finally {
    refreshing.value = false
  }
}

async function copyInstallCommand() {
  const command = runtime.value?.installCommand
  if (!command) {
    ElMessage.warning('当前没有可复制的安装命令')
    return
  }
  await navigator.clipboard.writeText(command)
  ElMessage.success('安装命令已复制')
}

async function handleExportBundle() {
  try {
    exporting.value = true
    const target = await settingsStore.exportBundle()
    ElMessage.success(`配置已导出：${target}`)
  } catch (error) {
    if (String(error).includes('已取消导出')) {
      return
    }
    ElMessage.error(`配置导出失败：${String(error)}`)
  } finally {
    exporting.value = false
  }
}

async function handleImportBundle() {
  try {
    importing.value = true
    await settingsStore.importBundle()
    ElMessage.success('配置已导入并应用')
  } catch (error) {
    if (String(error).includes('已取消导入')) {
      return
    }
    ElMessage.error(`配置导入失败：${String(error)}`)
  } finally {
    importing.value = false
  }
}
</script>

<template>
  <div class="panel-grid">
    <el-card shadow="never">
      <template #header>系统设置</template>
      <el-form label-width="140px">
        <el-form-item label="主题模式">
          <el-radio-group v-model="settingsStore.system.theme">
            <el-radio-button label="light">亮色</el-radio-button>
            <el-radio-button label="dark">暗色</el-radio-button>
          </el-radio-group>
        </el-form-item>
        <el-form-item label="自动打开目录">
          <el-switch v-model="settingsStore.system.autoOpenOutputDir" />
        </el-form-item>
        <el-form-item label="日志级别">
          <el-select v-model="settingsStore.system.logLevel" style="width: 240px">
            <el-option label="info" value="info" />
            <el-option label="debug" value="debug" />
            <el-option label="warn" value="warn" />
          </el-select>
        </el-form-item>
      </el-form>
      <div class="settings-actions">
        <el-button type="primary" @click="handleSave">保存设置</el-button>
      </div>
    </el-card>

    <el-card shadow="never">
      <template #header>配置迁移</template>
      <div class="bundle-copy">
        <strong>整体导入导出</strong>
        <p>导出基础信息、AI 配置、备注、系统设置和模板元数据，便于换机迁移或备份恢复。</p>
      </div>
      <div class="bundle-actions">
        <el-button :loading="exporting" @click="handleExportBundle">导出配置包</el-button>
        <el-button type="primary" plain :loading="importing" @click="handleImportBundle">导入配置包</el-button>
      </div>
      <el-alert
        title="导入时会覆盖当前本地配置，但不会删除历史任务记录。"
        type="warning"
        :closable="false"
        show-icon
        class="bundle-alert"
      />
    </el-card>

    <el-card shadow="never">
      <template #header>
        <div class="runtime-header">
          <span>运行时诊断</span>
          <el-button :loading="refreshing" @click="handleRefreshRuntime">
            <el-icon><Refresh /></el-icon>
            <span>刷新诊断</span>
          </el-button>
        </div>
      </template>

      <el-alert
        :title="settingsStore.runtimeMessage"
        :type="isBrowserMock ? 'info' : runtime?.engineReady ? 'success' : 'warning'"
        :closable="false"
        show-icon
      />

      <el-descriptions :column="1" border class="runtime-descriptions">
        <el-descriptions-item label="引擎状态">
          <el-tag :type="isBrowserMock ? 'info' : runtime?.engineReady ? 'success' : 'danger'">
            {{ isBrowserMock ? '浏览器模拟可用' : runtime?.engineReady ? '可启动真实引擎' : '需修复环境' }}
          </el-tag>
        </el-descriptions-item>
        <el-descriptions-item label="运行模式">
          <el-tag :type="isBrowserMock ? 'warning' : 'success'">
            {{ isBrowserMock ? '浏览器调试模式' : '桌面应用模式' }}
          </el-tag>
        </el-descriptions-item>
        <el-descriptions-item label="Python 可用">
          {{ runtime?.pythonAvailable ? '是' : '否' }}
        </el-descriptions-item>
        <el-descriptions-item label="依赖齐全">
          {{ runtime?.pythonDependenciesOk ? '是' : '否' }}
        </el-descriptions-item>
        <el-descriptions-item label="缺失模块">
          <div v-if="missingModules.length" class="tag-row">
            <el-tag v-for="moduleName in missingModules" :key="moduleName" type="danger" effect="plain">
              {{ moduleName }}
            </el-tag>
          </div>
          <span v-else>-</span>
        </el-descriptions-item>
        <el-descriptions-item label="Python 命令">
          {{ runtime?.pythonCommand ?? '-' }}
        </el-descriptions-item>
        <el-descriptions-item label="requirements 路径">
          {{ runtime?.requirementsPath ?? '-' }}
        </el-descriptions-item>
        <el-descriptions-item label="引擎入口">
          {{ runtime?.engineEntry ?? '-' }}
        </el-descriptions-item>
        <el-descriptions-item label="数据目录">
          {{ runtime?.dataDir ?? '-' }}
        </el-descriptions-item>
        <el-descriptions-item label="存储路径">
          {{ runtime?.dbPath ?? '-' }}
        </el-descriptions-item>
      </el-descriptions>

      <div v-if="hasInstallCommand" class="install-guide">
        <div class="install-guide-head">
          <strong>依赖安装指引</strong>
          <el-button text type="primary" @click="copyInstallCommand">复制命令</el-button>
        </div>
        <pre class="install-command">{{ runtime?.installCommand }}</pre>
      </div>
    </el-card>
  </div>
</template>

<style scoped>
.runtime-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
}

.bundle-copy p {
  margin: 10px 0 0;
  color: #64748b;
  line-height: 1.7;
}

.bundle-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
  margin-top: 18px;
}

.bundle-alert {
  margin-top: 16px;
}

.runtime-descriptions {
  margin-top: 16px;
}

.tag-row {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.install-guide {
  margin-top: 16px;
  padding: 16px;
  border: 1px solid #fed7aa;
  border-radius: 16px;
  background: #fff7ed;
}

.install-guide-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
}

.install-command {
  margin: 12px 0 0;
  padding: 12px 14px;
  border-radius: 12px;
  background: #111827;
  color: #f9fafb;
  font-family: Consolas, 'Courier New', monospace;
  font-size: 13px;
  line-height: 1.6;
  white-space: pre-wrap;
  word-break: break-all;
}
</style>
