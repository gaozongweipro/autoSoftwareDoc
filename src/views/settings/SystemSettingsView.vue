<script setup lang="ts">
import { ElMessage } from 'element-plus'

import { useSettingsStore } from '@/stores/settings'

const settingsStore = useSettingsStore()

async function handleSave() {
  await settingsStore.saveSystem()
  ElMessage.success('系统设置已保存')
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
      <template #header>运行时诊断</template>
      <el-descriptions :column="1" border>
        <el-descriptions-item label="运行模式">
          <el-tag :type="settingsStore.runtime?.engineEntry === 'browser-mock' ? 'warning' : 'success'">
            {{ settingsStore.runtime?.engineEntry === 'browser-mock' ? '浏览器调试模式' : '桌面应用模式' }}
          </el-tag>
        </el-descriptions-item>
        <el-descriptions-item label="Python 可用">
          {{ settingsStore.runtime?.pythonAvailable ? '是' : '否' }}
        </el-descriptions-item>
        <el-descriptions-item label="Python 命令">
          {{ settingsStore.runtime?.pythonCommand ?? '-' }}
        </el-descriptions-item>
        <el-descriptions-item label="引擎入口">
          {{ settingsStore.runtime?.engineEntry ?? '-' }}
        </el-descriptions-item>
        <el-descriptions-item label="数据目录">
          {{ settingsStore.runtime?.dataDir ?? '-' }}
        </el-descriptions-item>
        <el-descriptions-item label="存储路径">
          {{ settingsStore.runtime?.dbPath ?? '-' }}
        </el-descriptions-item>
      </el-descriptions>
    </el-card>
  </div>
</template>
