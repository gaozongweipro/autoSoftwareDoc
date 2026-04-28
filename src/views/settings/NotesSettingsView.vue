<script setup lang="ts">
import { ElMessage } from 'element-plus'

import { useSettingsStore } from '@/stores/settings'

const settingsStore = useSettingsStore()

async function handleSave() {
  await settingsStore.saveNotesValue()
  ElMessage.success('备注信息已保存')
}
</script>

<template>
  <el-card shadow="never">
    <template #header>备注信息</template>
    <el-input
      v-model="settingsStore.notes"
      type="textarea"
      :rows="10"
      placeholder="填写补充要求、软著说明偏好或约束条件"
    />
    <div class="settings-actions" style="margin-top: 16px">
      <el-button type="primary" @click="handleSave">保存备注</el-button>
    </div>
  </el-card>
</template>
