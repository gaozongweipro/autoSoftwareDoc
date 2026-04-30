import { defineStore } from 'pinia'
import { computed, ref } from 'vue'

import type {
  AISettings,
  BasicSettings,
  BootstrapPayload,
  RuntimeStatus,
  SystemSettings,
  TemplateRecord
} from '@/types'
import {
  exportTemplatesConfig,
  exportSettingsBundle,
  importTemplatesConfig,
  importSettingsBundle,
  pickOutputDir,
  pickTemplateFiles,
  reparseTemplates,
  refreshRuntimeStatus,
  saveAISettings,
  saveBasicSettings,
  saveNotes,
  saveSystemSettings,
  saveTemplates,
  testAISettings
} from '@/tauri'

function defaultBasic(): BasicSettings {
  return {
    outputDir: '',
    copyrightOwner: '',
    address: '',
    postalCode: '',
    contactPerson: '',
    phone: '',
    email: '',
    mobile: '',
    fax: '',
    bankName: '',
    bankAccount: '',
    applicantName: ''
  }
}

function defaultAI(): AISettings {
  return {
    baseUrl: 'https://api.openai.com/v1',
    apiKey: '',
    model: 'gpt-4.1',
    lastTestedAt: null,
    connectionStatus: 'untested',
    connectionMessage: '尚未测试连接'
  }
}

function defaultSystem(): SystemSettings {
  return {
    theme: 'light',
    autoOpenOutputDir: false,
    logLevel: 'info'
  }
}

export const useSettingsStore = defineStore('settings', () => {
  const basic = ref<BasicSettings>(defaultBasic())
  const ai = ref<AISettings>(defaultAI())
  const notes = ref('')
  const system = ref<SystemSettings>(defaultSystem())
  const templates = ref<TemplateRecord[]>([])
  const runtime = ref<RuntimeStatus | null>(null)
  const runtimeMessage = ref('')

  const isDark = computed(() => system.value.theme === 'dark')

  function updateRuntimeMessage(nextRuntime: RuntimeStatus | null) {
    runtime.value = nextRuntime
    runtimeMessage.value = nextRuntime?.engineEntry === 'browser-mock'
      ? '当前运行在浏览器调试模式，使用 localStorage 模拟后端'
      : nextRuntime?.engineReady
        ? `Python 引擎可用：${nextRuntime.pythonCommand ?? 'auto'}`
        : nextRuntime?.pythonAvailable
          ? `Python 已检测到，但缺少依赖：${nextRuntime.missingPythonModules.join('、') || '请检查 requirements'}`
          : 'Python 引擎不可用，请安装或修复可执行的 Python 3 环境'
  }

  function hydrate(payload: BootstrapPayload) {
    basic.value = payload.basic
    ai.value = payload.ai
    notes.value = payload.notes
    system.value = payload.system
    templates.value = payload.templates
    updateRuntimeMessage(payload.runtime)
  }

  async function saveBasic() {
    basic.value = await saveBasicSettings(basic.value)
  }

  async function chooseOutputDir() {
    const selected = await pickOutputDir()
    if (selected) {
      basic.value.outputDir = selected
    }
  }

  async function saveAI() {
    ai.value = await saveAISettings(ai.value)
  }

  async function testAI() {
    ai.value.connectionStatus = 'testing'
    ai.value.connectionMessage = '连接测试中...'
    ai.value = await testAISettings(ai.value)
  }

  async function saveNotesValue() {
    notes.value = await saveNotes(notes.value)
  }

  async function saveSystem() {
    system.value = await saveSystemSettings(system.value)
    document.documentElement.dataset.theme = system.value.theme
  }

  async function refreshRuntime() {
    updateRuntimeMessage(await refreshRuntimeStatus())
  }

  async function exportBundle() {
    return exportSettingsBundle()
  }

  async function importBundle() {
    const payload = await importSettingsBundle()
    hydrate(payload)
    document.documentElement.dataset.theme = payload.system.theme
    return payload
  }

  async function importTemplates() {
    templates.value = await pickTemplateFiles()
  }

  async function exportTemplateConfig() {
    return exportTemplatesConfig()
  }

  async function importTemplateConfig() {
    templates.value = await importTemplatesConfig()
    return templates.value
  }

  async function reparseTemplateMeta(templateIds?: string[]) {
    templates.value = await reparseTemplates(templateIds)
  }

  async function removeTemplate(templateId: string) {
    templates.value = templates.value.filter((item) => item.id !== templateId)
    templates.value = await saveTemplates(templates.value)
  }

  /** 更新单个模板的可编辑字段（显示名称、类型、备注） */
  async function updateTemplate(updated: import('@/types').TemplateRecord) {
    templates.value = templates.value.map((t) =>
      t.id === updated.id ? { ...t, ...updated } : t
    )
    templates.value = await saveTemplates(templates.value)
  }

  async function clearTemplates() {
    templates.value = await saveTemplates([])
  }

  return {
    basic,
    ai,
    notes,
    system,
    templates,
    runtime,
    runtimeMessage,
    isDark,
    hydrate,
    saveBasic,
    chooseOutputDir,
    saveAI,
    testAI,
    saveNotesValue,
    saveSystem,
    refreshRuntime,
    exportBundle,
    importBundle,
    importTemplates,
    exportTemplateConfig,
    importTemplateConfig,
    reparseTemplateMeta,
    removeTemplate,
    updateTemplate,
    clearTemplates
  }
})
