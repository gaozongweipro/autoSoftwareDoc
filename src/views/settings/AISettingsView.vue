<script setup lang="ts">
import { ref } from 'vue'
import type { FormInstance, FormRules } from 'element-plus'
import { ElMessage } from 'element-plus'

import { useSettingsStore } from '@/stores/settings'

const settingsStore = useSettingsStore()
const formRef = ref<FormInstance>()

const presets = [
  { label: 'GPT-4.1', baseUrl: 'https://api.openai.com/v1', model: 'gpt-4.1' },
  { label: 'GPT-4o', baseUrl: 'https://api.openai.com/v1', model: 'gpt-4o' },
  { label: 'Claude Sonnet', baseUrl: 'https://api.anthropic.com', model: 'claude-sonnet-4-0' },
  { label: 'OpenAI兼容', baseUrl: 'https://your-endpoint/v1', model: 'custom-model' }
]

function applyPreset(baseUrl: string, model: string) {
  settingsStore.ai.baseUrl = baseUrl
  settingsStore.ai.model = model
}

async function handleSave() {
  const valid = await formRef.value?.validate().catch(() => false)
  if (!valid) {
    return
  }
  await settingsStore.saveAI()
  ElMessage.success('AI 配置已保存')
}

async function handleTest() {
  const valid = await formRef.value?.validate().catch(() => false)
  if (!valid) {
    return
  }
  await settingsStore.testAI()
  ElMessage.success('连接测试已完成')
}

const rules: FormRules = {
  baseUrl: [{ required: true, message: '请输入 Base URL', trigger: 'blur' }],
  apiKey: [{ required: true, message: '请输入 API Key', trigger: 'blur' }],
  model: [{ required: true, message: '请输入模型名称', trigger: 'blur' }]
}
</script>

<template>
  <div class="panel-grid">
    <el-card shadow="never">
      <template #header>AI 服务配置</template>
      <el-form ref="formRef" :model="settingsStore.ai" :rules="rules" label-width="120px">
        <el-form-item label="Base URL" prop="baseUrl">
          <el-input v-model="settingsStore.ai.baseUrl" />
        </el-form-item>
        <el-form-item label="API Key" prop="apiKey">
          <el-input v-model="settingsStore.ai.apiKey" show-password />
        </el-form-item>
        <el-form-item label="Model" prop="model">
          <el-input v-model="settingsStore.ai.model" />
        </el-form-item>
      </el-form>
      <div style="display: flex; gap: 10px; flex-wrap: wrap; margin-bottom: 16px">
        <el-button
          v-for="preset in presets"
          :key="preset.label"
          @click="applyPreset(preset.baseUrl, preset.model)"
        >
          {{ preset.label }}
        </el-button>
      </div>
      <div class="settings-actions">
        <el-button @click="handleSave">保存配置</el-button>
        <el-button type="success" :loading="settingsStore.ai.connectionStatus === 'testing'" @click="handleTest">
          测试连接
        </el-button>
      </div>
    </el-card>

    <el-card shadow="never">
      <template #header>连接状态</template>
      <el-descriptions :column="1" border>
        <el-descriptions-item label="状态">
          <el-tag
            :type="
              settingsStore.ai.connectionStatus === 'connected'
                ? 'success'
                : settingsStore.ai.connectionStatus === 'failed'
                  ? 'danger'
                  : settingsStore.ai.connectionStatus === 'testing'
                    ? 'warning'
                    : 'info'
            "
          >
            {{ settingsStore.ai.connectionStatus }}
          </el-tag>
        </el-descriptions-item>
        <el-descriptions-item label="说明">
          {{ settingsStore.ai.connectionMessage }}
        </el-descriptions-item>
        <el-descriptions-item label="上次测试">
          {{ settingsStore.ai.lastTestedAt ?? '-' }}
        </el-descriptions-item>
      </el-descriptions>
    </el-card>
  </div>
</template>
