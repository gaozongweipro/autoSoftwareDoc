<script setup lang="ts">
import { ElMessage } from 'element-plus'

import { useSettingsStore } from '@/stores/settings'

const settingsStore = useSettingsStore()

async function handleImport() {
  await settingsStore.importTemplates()
  ElMessage.success('模板元数据已更新')
}

async function handleRemove(templateId: string) {
  await settingsStore.removeTemplate(templateId)
  ElMessage.success('模板已删除')
}

async function handleClear() {
  await settingsStore.clearTemplates()
  ElMessage.success('模板列表已清空')
}
</script>

<template>
  <el-card shadow="never">
    <template #header>
      <div style="display: flex; justify-content: space-between; align-items: center">
        <span>模板配置（{{ settingsStore.templates.length }}）</span>
        <div style="display: flex; gap: 10px">
          <el-button :disabled="!settingsStore.templates.length" @click="handleClear">清空列表</el-button>
          <el-button type="primary" @click="handleImport">导入模板</el-button>
        </div>
      </div>
    </template>

    <el-alert
      title="一期仅保存模板文件元数据，解析与变量映射在二期接入。"
      type="info"
      :closable="false"
      style="margin-bottom: 16px"
    />

    <el-table :data="settingsStore.templates" empty-text="暂无模板">
      <el-table-column prop="name" label="模板名称" min-width="200" />
      <el-table-column prop="path" label="文件路径" min-width="280" />
      <el-table-column prop="status" label="状态" width="120" />
      <el-table-column prop="placeholderCount" label="占位符数" width="120" />
      <el-table-column prop="updatedAt" label="更新时间" min-width="180" />
      <el-table-column label="操作" width="120">
        <template #default="{ row }">
          <el-button link type="danger" @click="handleRemove(row.id)">删除</el-button>
        </template>
      </el-table-column>
    </el-table>
  </el-card>
</template>
