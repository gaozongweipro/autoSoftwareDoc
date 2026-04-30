<script setup lang="ts">
import { computed, ref } from 'vue'
import type { FormInstance, FormRules } from 'element-plus'
import { ElMessage } from 'element-plus'

import { useSettingsStore } from '@/stores/settings'

const settingsStore = useSettingsStore()
const formRef = ref<FormInstance>()

type PresetCard = {
  label: string
  brand: string
  baseUrl: string
  model: string
  summary: string
  tone: 'blue' | 'ink' | 'rose' | 'emerald'
}

const presets: PresetCard[] = [
  {
    label: 'DeepSeek',
    brand: 'DS',
    baseUrl: 'https://api.deepseek.com/v1',
    model: 'deepseek-chat',
    summary: '通用文本、代码摘要与文档生成',
    tone: 'blue'
  },
  {
    label: 'Kimi',
    brand: 'KM',
    baseUrl: 'https://api.moonshot.cn/v1',
    model: 'moonshot-v1-8k',
    summary: '长文本理解与中文内容生成',
    tone: 'ink'
  },
  {
    label: 'MiniMax',
    brand: 'MM',
    baseUrl: 'https://api.minimax.chat/v1',
    model: 'abab6.5s-chat',
    summary: '适合多轮问答与轻量内容生产',
    tone: 'rose'
  },
  {
    label: '本地模型',
    brand: 'LM',
    baseUrl: 'http://127.0.0.1:1234/v1',
    model: 'local-model',
    summary: '用于本地推理或兼容 OpenAI 的代理服务',
    tone: 'emerald'
  }
]

function applyPreset(baseUrl: string, model: string) {
  settingsStore.ai.baseUrl = baseUrl
  settingsStore.ai.model = model
  settingsStore.ai.connectionStatus = 'untested'
  settingsStore.ai.connectionMessage = '预设已应用，请填写 API 密钥后测试连接'
}

function handleClearKey() {
  settingsStore.ai.apiKey = ''
  settingsStore.ai.connectionStatus = 'untested'
  settingsStore.ai.connectionMessage = 'API 密钥已清空，请重新填写后测试连接'
}

function handleReset() {
  const defaultPreset = presets[0]
  settingsStore.ai.baseUrl = defaultPreset.baseUrl
  settingsStore.ai.model = defaultPreset.model
  settingsStore.ai.apiKey = ''
  settingsStore.ai.lastTestedAt = null
  settingsStore.ai.connectionStatus = 'untested'
  settingsStore.ai.connectionMessage = '已恢复默认预设，请重新填写 API 密钥'
}

async function handleSave() {
  const valid = await formRef.value?.validate().catch(() => false)
  if (!valid) {
    return
  }
  settingsStore.ai.apiKey = settingsStore.ai.apiKey.trim()
  await settingsStore.saveAI()
  ElMessage.success('AI 配置已保存')
}

async function handleTest() {
  const valid = await formRef.value?.validate().catch(() => false)
  if (!valid) {
    return
  }
  settingsStore.ai.apiKey = settingsStore.ai.apiKey.trim()
  await settingsStore.testAI()
  ElMessage.success('连接测试已完成')
}

const rules: FormRules = {
  baseUrl: [{ required: true, message: '请输入 API 地址', trigger: 'blur' }],
  apiKey: [{ required: true, message: '请输入 API 密钥', trigger: 'blur' }],
  model: [{ required: true, message: '请输入模型名称', trigger: 'blur' }]
}

const activePreset = computed(
  () =>
    presets.find(
      (preset) =>
        settingsStore.ai.baseUrl.trim() === preset.baseUrl &&
        settingsStore.ai.model.trim() === preset.model
    ) ?? null
)

const providerLabel = computed(() => {
  if (activePreset.value) {
    return activePreset.value.label
  }
  const baseUrl = settingsStore.ai.baseUrl.trim().toLowerCase()
  if (baseUrl.includes('deepseek')) return 'DeepSeek'
  if (baseUrl.includes('moonshot') || baseUrl.includes('kimi')) return 'Kimi'
  if (baseUrl.includes('minimax')) return 'MiniMax'
  if (baseUrl.includes('localhost') || baseUrl.includes('127.0.0.1')) return '本地模型'
  return '自定义服务'
})

const statusMeta = computed(() => {
  switch (settingsStore.ai.connectionStatus) {
    case 'connected':
      return {
        label: '已连接',
        description: '连接成功，可以正常使用 AI 服务',
        icon: 'SuccessFilled',
        tone: 'success'
      }
    case 'failed':
      return {
        label: '连接失败',
        description: '测试未通过，请检查地址、模型或密钥',
        icon: 'CircleCloseFilled',
        tone: 'danger'
      }
    case 'testing':
      return {
        label: '测试中',
        description: '正在发起连接测试，请稍候',
        icon: 'Loading',
        tone: 'warning'
      }
    default:
      return {
        label: '未测试',
        description: '当前尚未验证连接状态',
        icon: 'InfoFilled',
        tone: 'neutral'
      }
  }
})

const modelOptions = computed(() => {
  const options = presets.map((preset) => ({
    label: `${preset.label} · ${preset.model}`,
    value: preset.model
  }))
  if (!options.some((item) => item.value === settingsStore.ai.model.trim()) && settingsStore.ai.model.trim()) {
    options.unshift({
      label: `当前模型 · ${settingsStore.ai.model.trim()}`,
      value: settingsStore.ai.model.trim()
    })
  }
  return options
})

const formattedLastTestedAt = computed(() => {
  if (!settingsStore.ai.lastTestedAt) {
    return '-'
  }
  const parsed = new Date(settingsStore.ai.lastTestedAt)
  if (Number.isNaN(parsed.getTime())) {
    return settingsStore.ai.lastTestedAt
  }
  return new Intl.DateTimeFormat('zh-CN', {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
    hour12: false
  }).format(parsed)
})

const endpointHost = computed(() => {
  try {
    return new URL(settingsStore.ai.baseUrl).host
  } catch {
    return settingsStore.ai.baseUrl || '-'
  }
})

const modelCapability = computed(() => {
  const model = settingsStore.ai.model.toLowerCase()
  if (model.includes('deepseek')) return '文本生成、代码分析、摘要整理'
  if (model.includes('moonshot') || model.includes('kimi')) return '长文本理解、中文问答、知识整理'
  if (model.includes('abab') || model.includes('minimax')) return '多轮问答、轻量创作、客服型回复'
  if (providerLabel.value === '本地模型') return '本地推理、兼容接口调用、自定义工作流'
  return '文本生成、结构化分析、文档辅助编写'
})
</script>

<template>
  <div class="ai-settings-view">
    <div class="ai-layout">
      <div class="ai-main-column">
        <section class="ai-section-card">
          <div class="section-heading">
            <div>
              <h3>AI 服务配置</h3>
              <p>配置 AI 服务连接参数和模型选择，用于生成代码摘要和文档内容。</p>
            </div>
          </div>

          <div class="section-label">预设模型快速选择</div>
          <div class="preset-grid">
            <button
              v-for="preset in presets"
              :key="preset.label"
              type="button"
              class="preset-card"
              :class="[preset.tone, { active: activePreset?.label === preset.label }]"
              @click="applyPreset(preset.baseUrl, preset.model)"
            >
              <div class="preset-brand">{{ preset.brand }}</div>
              <div class="preset-copy">
                <div class="preset-title">{{ preset.label }}</div>
                <div class="preset-summary">{{ preset.summary }}</div>
              </div>
            </button>
          </div>
        </section>

        <section class="ai-section-card">
          <div class="section-heading">
            <div>
              <h3>API 配置</h3>
              <p>使用真实持久化字段组织布局，不额外引入虚假测试数据。</p>
            </div>
            <div class="provider-pill">{{ providerLabel }}</div>
          </div>

          <el-form ref="formRef" :model="settingsStore.ai" :rules="rules" label-position="top" class="ai-form">
            <div class="ai-form-grid">
              <el-form-item label="API 地址" prop="baseUrl" class="field-span-2">
                <el-input
                  v-model="settingsStore.ai.baseUrl"
                  placeholder="https://api.example.com/v1"
                />
              </el-form-item>

              <el-form-item label="模型名称" prop="model">
                <el-select
                  v-model="settingsStore.ai.model"
                  filterable
                  allow-create
                  default-first-option
                  placeholder="请选择或输入模型"
                >
                  <el-option
                    v-for="option in modelOptions"
                    :key="option.value"
                    :label="option.label"
                    :value="option.value"
                  />
                </el-select>
              </el-form-item>

              <el-form-item label="服务商">
                <el-input :model-value="providerLabel" disabled />
              </el-form-item>

              <el-form-item label="API 密钥" prop="apiKey" class="field-span-2">
                <div class="key-row">
                  <el-input
                    v-model="settingsStore.ai.apiKey"
                    show-password
                    placeholder="请输入 API Key"
                  />
                  <el-button class="clear-key-btn" @click="handleClearKey">清除</el-button>
                </div>
              </el-form-item>
            </div>
          </el-form>

          <div class="tip-grid">
            <div class="tip-card">
              <strong>本地保存</strong>
              <span>API 密钥仅存储在本地配置中，不会同步到其他服务。</span>
            </div>
            <div class="tip-card">
              <strong>连接校验</strong>
              <span>测试连接会直接请求配置的 API 地址，以验证密钥和模型配置。</span>
            </div>
            <div class="tip-card">
              <strong>兼容接入</strong>
              <span>支持兼容 OpenAI 风格的网关、本地代理和第三方服务。</span>
            </div>
          </div>

          <div class="section-actions">
            <el-button class="action-reset" @click="handleReset">重置</el-button>
            <div class="action-group">
              <el-button
                class="action-test"
                :loading="settingsStore.ai.connectionStatus === 'testing'"
                @click="handleTest"
              >
                测试连接
              </el-button>
              <el-button type="primary" class="action-save" @click="handleSave">保存配置</el-button>
            </div>
          </div>
        </section>
      </div>

      <aside class="ai-side-column">
        <section class="side-card">
          <div class="side-card-head">
            <h3>连接状态</h3>
            <el-button
              link
              type="primary"
              :loading="settingsStore.ai.connectionStatus === 'testing'"
              @click="handleTest"
            >
              测试连接
            </el-button>
          </div>

          <div class="connection-status" :class="statusMeta.tone">
            <div class="status-icon">
              <el-icon><component :is="statusMeta.icon" /></el-icon>
            </div>
            <div class="status-copy">
              <strong>{{ statusMeta.label }}</strong>
              <span>{{ statusMeta.description }}</span>
            </div>
          </div>

          <div class="side-meta-grid">
            <div class="meta-item">
              <span>服务商</span>
              <strong>{{ providerLabel }}</strong>
            </div>
            <div class="meta-item">
              <span>当前模型</span>
              <strong>{{ settingsStore.ai.model || '-' }}</strong>
            </div>
            <div class="meta-item">
              <span>接口主机</span>
              <strong>{{ endpointHost }}</strong>
            </div>
            <div class="meta-item">
              <span>上次测试</span>
              <strong>{{ formattedLastTestedAt }}</strong>
            </div>
          </div>
        </section>

        <section class="side-card tone-soft">
          <div class="side-title">测试结果</div>
          <div class="result-badge" :class="statusMeta.tone">
            {{ statusMeta.label }}
          </div>
          <p class="result-message">{{ settingsStore.ai.connectionMessage }}</p>
        </section>

        <section class="side-card">
          <div class="side-title">模型信息</div>
          <div class="side-list">
            <div class="side-list-item">
              <span>模型名称</span>
              <strong>{{ settingsStore.ai.model || '-' }}</strong>
            </div>
            <div class="side-list-item">
              <span>模型类型</span>
              <strong>{{ providerLabel === '本地模型' ? '本地或代理模型' : '在线对话模型' }}</strong>
            </div>
            <div class="side-list-item">
              <span>适用能力</span>
              <strong>{{ modelCapability }}</strong>
            </div>
          </div>
        </section>

        <section class="side-card tone-tip">
          <div class="side-title">使用提示</div>
          <ul class="tip-list">
            <li>请确保 API 地址包含完整协议头，并指向可访问的接口根路径。</li>
            <li>建议保存配置后立即测试，避免在生成任务阶段才暴露连接问题。</li>
            <li>本地模型或代理服务通常需要先启动，再执行连接测试。</li>
          </ul>
        </section>
      </aside>
    </div>
  </div>
</template>

<style scoped>
.ai-settings-view {
  min-height: 0;
}

.ai-layout {
  display: grid;
  grid-template-columns: minmax(0, 1.65fr) 320px;
  gap: 18px;
}

.ai-main-column,
.ai-side-column {
  min-width: 0;
}

.ai-main-column {
  display: flex;
  flex-direction: column;
  gap: 18px;
}

.ai-side-column {
  display: flex;
  flex-direction: column;
  gap: 16px;
  position: sticky;
  top: 0;
  align-self: start;
}

.ai-section-card,
.side-card {
  border: 1px solid #e5e7eb;
  border-radius: 24px;
  background: #ffffff;
  box-shadow: 0 10px 30px rgba(15, 23, 42, 0.04);
}

.ai-section-card {
  padding: 24px;
}

.section-heading {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
}

.section-heading h3 {
  margin: 0;
  font-size: 22px;
  line-height: 1.2;
  color: #0f172a;
}

.section-heading p {
  margin: 8px 0 0;
  color: #64748b;
  font-size: 14px;
  line-height: 1.6;
}

.section-label {
  margin-top: 22px;
  margin-bottom: 14px;
  font-size: 14px;
  font-weight: 700;
  color: #334155;
}

.preset-grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 14px;
}

.preset-card {
  padding: 18px 16px;
  border: 1px solid #dfe7f3;
  border-radius: 18px;
  background: linear-gradient(180deg, #ffffff 0%, #fbfdff 100%);
  display: flex;
  align-items: center;
  gap: 14px;
  text-align: left;
  cursor: pointer;
  transition: all 0.2s ease;
}

.preset-card:hover,
.preset-card.active {
  transform: translateY(-1px);
  border-color: #bfd3ff;
  box-shadow: 0 14px 28px rgba(37, 99, 235, 0.08);
}

.preset-card.active {
  background: linear-gradient(180deg, #f8fbff 0%, #eef6ff 100%);
}

.preset-brand {
  width: 44px;
  height: 44px;
  border-radius: 14px;
  display: grid;
  place-items: center;
  font-size: 14px;
  font-weight: 800;
  color: #ffffff;
  flex-shrink: 0;
}

.preset-card.blue .preset-brand {
  background: linear-gradient(135deg, #3b82f6 0%, #2563eb 100%);
}

.preset-card.ink .preset-brand {
  background: linear-gradient(135deg, #111827 0%, #334155 100%);
}

.preset-card.rose .preset-brand {
  background: linear-gradient(135deg, #fb7185 0%, #f43f5e 100%);
}

.preset-card.emerald .preset-brand {
  background: linear-gradient(135deg, #22c55e 0%, #16a34a 100%);
}

.preset-copy {
  min-width: 0;
}

.preset-title {
  font-size: 16px;
  font-weight: 700;
  color: #0f172a;
}

.preset-summary {
  margin-top: 6px;
  font-size: 13px;
  line-height: 1.5;
  color: #64748b;
}

.provider-pill {
  flex-shrink: 0;
  min-height: 36px;
  padding: 0 14px;
  display: inline-flex;
  align-items: center;
  border-radius: 999px;
  background: #eff6ff;
  color: #2563eb;
  font-size: 13px;
  font-weight: 700;
}

.ai-form {
  margin-top: 22px;
}

.ai-form-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 4px 16px;
}

.field-span-2 {
  grid-column: 1 / -1;
}

.key-row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  gap: 12px;
}

.clear-key-btn {
  min-width: 78px;
  height: 42px;
  border-radius: 12px;
}

.tip-grid {
  margin-top: 8px;
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 12px;
}

.tip-card {
  padding: 16px;
  border-radius: 18px;
  border: 1px solid #e6edf7;
  background: linear-gradient(180deg, #fbfdff 0%, #f8fbff 100%);
}

.tip-card strong {
  display: block;
  font-size: 14px;
  color: #0f172a;
}

.tip-card span {
  display: block;
  margin-top: 8px;
  font-size: 13px;
  line-height: 1.6;
  color: #64748b;
}

.section-actions {
  margin-top: 22px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
}

.action-group {
  display: flex;
  align-items: center;
  gap: 12px;
}

.action-reset,
.action-test,
.action-save {
  min-width: 108px;
  height: 44px;
  border-radius: 14px;
}

.side-card {
  padding: 18px;
}

.side-card-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.side-card-head h3,
.side-title {
  margin: 0;
  font-size: 17px;
  font-weight: 800;
  color: #0f172a;
}

.connection-status {
  margin-top: 16px;
  padding: 16px;
  border-radius: 18px;
  display: flex;
  align-items: center;
  gap: 14px;
}

.connection-status.success {
  background: linear-gradient(180deg, #f1fbf4 0%, #ebf9ef 100%);
}

.connection-status.danger {
  background: linear-gradient(180deg, #fff5f5 0%, #fff1f2 100%);
}

.connection-status.warning {
  background: linear-gradient(180deg, #fff9eb 0%, #fff6db 100%);
}

.connection-status.neutral {
  background: linear-gradient(180deg, #f8fafc 0%, #f1f5f9 100%);
}

.status-icon {
  width: 42px;
  height: 42px;
  border-radius: 14px;
  display: grid;
  place-items: center;
  font-size: 22px;
  background: #ffffff;
  flex-shrink: 0;
}

.connection-status.success .status-icon {
  color: #16a34a;
}

.connection-status.danger .status-icon {
  color: #ef4444;
}

.connection-status.warning .status-icon {
  color: #d97706;
}

.connection-status.neutral .status-icon {
  color: #475569;
}

.status-copy {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.status-copy strong {
  font-size: 18px;
  color: #0f172a;
}

.status-copy span {
  color: #64748b;
  font-size: 13px;
  line-height: 1.5;
}

.side-meta-grid {
  margin-top: 16px;
  display: grid;
  gap: 10px;
}

.meta-item,
.side-list-item {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding: 12px 0;
  border-bottom: 1px solid #edf2f7;
}

.meta-item:last-child,
.side-list-item:last-child {
  border-bottom: 0;
  padding-bottom: 0;
}

.meta-item span,
.side-list-item span {
  color: #64748b;
  font-size: 13px;
  line-height: 1.5;
}

.meta-item strong,
.side-list-item strong {
  max-width: 60%;
  text-align: right;
  color: #0f172a;
  font-size: 13px;
  line-height: 1.5;
  word-break: break-word;
}

.tone-soft {
  background: linear-gradient(180deg, #fbfefc 0%, #f5fbf7 100%);
}

.result-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-height: 32px;
  margin-top: 14px;
  padding: 0 12px;
  border-radius: 999px;
  font-size: 13px;
  font-weight: 700;
}

.result-badge.success {
  background: #dcfce7;
  color: #15803d;
}

.result-badge.danger {
  background: #fee2e2;
  color: #b91c1c;
}

.result-badge.warning {
  background: #fef3c7;
  color: #b45309;
}

.result-badge.neutral {
  background: #e2e8f0;
  color: #475569;
}

.result-message {
  margin: 12px 0 0;
  color: #334155;
  font-size: 14px;
  line-height: 1.7;
}

.side-list {
  margin-top: 8px;
}

.tone-tip {
  background: linear-gradient(180deg, #f7fbff 0%, #f0f7ff 100%);
}

.tip-list {
  margin: 14px 0 0;
  padding-left: 18px;
  color: #475569;
  font-size: 13px;
  line-height: 1.7;
}

.tip-list li + li {
  margin-top: 8px;
}

.ai-form :deep(.el-form-item__label) {
  font-weight: 700;
  color: #334155;
}

.ai-form :deep(.el-input__wrapper),
.ai-form :deep(.el-select__wrapper) {
  min-height: 44px;
}

@media (max-width: 1380px) {
  .preset-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }

  .tip-grid {
    grid-template-columns: 1fr;
  }
}

@media (max-width: 1200px) {
  .ai-layout {
    grid-template-columns: 1fr;
  }

  .ai-side-column {
    position: static;
  }
}

@media (max-width: 760px) {
  .ai-section-card {
    padding: 18px;
  }

  .section-heading {
    flex-direction: column;
  }

  .preset-grid,
  .ai-form-grid {
    grid-template-columns: 1fr;
  }

  .field-span-2 {
    grid-column: auto;
  }

  .key-row,
  .section-actions,
  .action-group {
    grid-template-columns: 1fr;
    flex-direction: column;
    align-items: stretch;
  }

  .action-reset,
  .action-test,
  .action-save {
    width: 100%;
  }

  .meta-item,
  .side-list-item {
    flex-direction: column;
  }

  .meta-item strong,
  .side-list-item strong {
    max-width: none;
    text-align: left;
  }
}
</style>
