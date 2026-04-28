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
  pickOutputDir,
  pickTemplateFiles,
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

  function hydrate(payload: BootstrapPayload) {
    basic.value = payload.basic
    ai.value = payload.ai
    notes.value = payload.notes
    system.value = payload.system
    templates.value = payload.templates
    runtime.value = payload.runtime
    runtimeMessage.value = payload.runtime.pythonAvailable
      ? `Python 引擎可用：${payload.runtime.pythonCommand ?? 'auto'}`
      : payload.runtime.engineEntry === 'browser-mock'
        ? '当前运行在浏览器调试模式，使用 localStorage 模拟后端'
        : 'Python 引擎不可用，当前使用一期内置模拟执行'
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

  async function importTemplates() {
    templates.value = await pickTemplateFiles()
  }

  async function removeTemplate(templateId: string) {
    templates.value = templates.value.filter((item) => item.id !== templateId)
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
    importTemplates,
    removeTemplate,
    clearTemplates
  }
})
