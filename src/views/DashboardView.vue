<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import { useRouter } from 'vue-router'

import { useTaskStore } from '@/stores/tasks'
import { useSettingsStore } from '@/stores/settings'
import { readTextFile, writeTextFile } from '@/tauri'
import type { SystemType, TaskArtifact, TaskNode, TaskStatus } from '@/types'

const router = useRouter()
const taskStore = useTaskStore()
const settingsStore = useSettingsStore()

const form = reactive({
  title: '',
  systemType: 'web' as SystemType
})

const packaging = ref(false)
const consoleVisible = ref(false)
const asideCollapsed = ref(false)
const preflightVisible = ref(false)
const preflightRunning = ref(false)
const tickNow = ref(Date.now())
const artifactDialogVisible = ref(false)
const artifactDialogMode = ref<'view' | 'edit'>('view')
const artifactDialogTitle = ref('')
const artifactDialogPath = ref('')
const artifactDialogContent = ref('')
const artifactDialogLoading = ref(false)
const artifactSaving = ref(false)
let tickTimer: number | null = null

type PreflightStatus = 'pending' | 'running' | 'success' | 'failed'
type PreflightStep = {
  key: string
  label: string
  description: string
  status: PreflightStatus
  message: string
}

const preflightSteps = ref<PreflightStep[]>([])

const editableExtensions = new Set(['.md', '.txt', '.json', '.html', '.htm', '.svg', '.css', '.js', '.ts', '.xml', '.csv'])

const systemTypeOptions: Array<{ label: string; value: SystemType; icon: string }> = [
  { label: 'Web端', value: 'web', icon: 'Monitor' },
  { label: '移动端', value: 'mobile', icon: 'Iphone' }
]

const statusTextMap: Record<TaskStatus, string> = {
  pending: '等待中',
  running: '执行中',
  completed: '已完成',
  failed: '失败',
  stopped: '已暂停'
}

const currentTask = computed(() => taskStore.currentTask)
const currentStats = computed(() => currentTask.value?.result.stats)
const runtime = computed(() => settingsStore.runtime)
const taskPhases = computed(() => currentTask.value?.phases ?? [])
const allNodes = computed(() => taskPhases.value.flatMap((phase) => phase.tasks))
const liveLogs = computed(() => taskStore.progressFeed)
const canRetryCurrentTask = computed(
  () => Boolean(currentTask.value && taskStore.canRetryTaskStatus(currentTask.value.status))
)
const canStartGenerate = computed(() => {
  const rt = runtime.value
  if (!rt) return true
  return rt.engineEntry === 'browser-mock' || rt.engineReady
})
const engineRuntimeIssue = computed(() => {
  const rt = runtime.value
  if (!rt || rt.engineEntry === 'browser-mock' || rt.engineReady) {
    return ''
  }
  if (!rt.pythonAvailable) {
    return '当前未检测到可执行的 Python 3 环境，真实生成任务已禁用。'
  }
  return `已检测到 Python，但缺少引擎依赖：${rt.missingPythonModules.join('、') || '请检查 requirements.txt'}`
})
const templateConfigured = computed(() => settingsStore.templates.length > 0)
const agentConfigured = computed(() => {
  const ai = settingsStore.ai
  return Boolean(ai.baseUrl.trim() && ai.apiKey.trim() && ai.model.trim())
})
const outputDirConfigured = computed(() => Boolean(settingsStore.basic.outputDir.trim()))
const agentAvailable = computed(() => {
  const rt = runtime.value
  if (rt?.engineEntry === 'browser-mock') return true
  return agentConfigured.value && settingsStore.ai.connectionStatus !== 'failed'
})
const generationPreflightIssues = computed(() => {
  const issues: string[] = []
  if (!outputDirConfigured.value) issues.push('请先配置产出文件地址')
  if (!agentConfigured.value) {
    issues.push('请先完整配置 Agent 的 Base URL、API Key 和模型')
  } else if (!agentAvailable.value) {
    issues.push('Agent 连接状态不可用，请重新测试或修复配置')
  }
  if (!templateConfigured.value) issues.push('请先上传并解析至少一个模板文件')
  if (!canStartGenerate.value) issues.push(engineRuntimeIssue.value || '当前运行环境不可用')
  return issues
})
const runningPhaseIndex = computed(() => {
  const index = taskPhases.value.findIndex((phase) => phase.status === 'running')
  if (index >= 0) return index
  return taskPhases.value.findIndex((phase) => phase.status === 'pending')
})
const elapsedSeconds = computed(() => {
  const task = currentTask.value
  if (!task) return 0
  const startedAt = new Date(task.createdAt).getTime()
  if (!Number.isFinite(startedAt)) return 0
  const endAt = task.completedAt
    ? new Date(task.completedAt).getTime()
    : task.status === 'running' || task.status === 'pending'
      ? tickNow.value
      : new Date(task.updatedAt).getTime()
  return Math.max(0, Math.floor((endAt - startedAt) / 1000))
})
const totalPercent = computed(() => {
  if (!allNodes.value.length) return 0
  const total = allNodes.value.reduce((sum, node) => sum + node.progress, 0)
  return Math.round(total / allNodes.value.length)
})
const elapsedLabel = computed(() => formatDuration(elapsedSeconds.value))
const estimatedRemain = computed(() => {
  if (!allNodes.value.length || totalPercent.value <= 0 || totalPercent.value >= 100) return '--:--:--'
  const elapsed = currentStats.value?.durationSeconds || elapsedSeconds.value
  if (!elapsed) return '--:--:--'
  const remain = Math.max(0, Math.round(elapsed * (100 - totalPercent.value) / totalPercent.value))
  return formatDuration(remain)
})
const currentPhaseTitle = computed(() => {
  const phase = taskPhases.value.find((item) => item.status === 'running')
  if (phase) return phase.name
  if (currentTask.value?.status === 'completed') return '执行完成'
  if (currentTask.value?.status === 'failed') return '执行失败'
  if (currentTask.value?.status === 'stopped') return '任务已暂停'
  return currentTask.value ? '等待执行下一阶段' : '尚未开始任务'
})
const latestAgentMessage = computed(() => {
  const logs = liveLogs.value
  return logs[logs.length - 1]?.message ?? '等待启动任务后显示 Agent 返回和执行进度'
})
const showResultSection = computed(() => currentTask.value?.status === 'completed')
const resultLinkLabel = computed(() => currentTask.value?.result.previewUrl ?? '未生成')
const resultDirLabel = computed(() => currentTask.value?.result.outputDir ?? (settingsStore.basic.outputDir || '未生成'))
const archivePathLabel = computed(() => currentTask.value?.result.archivePath ?? '')
const deliveryManifestPath = computed(() =>
  currentTask.value?.result.artifacts.find((item) => item.stage === 'package' && item.label === '交付清单')?.path ?? ''
)
const generationReportPath = computed(() =>
  currentTask.value?.result.artifacts.find((item) => item.type === 'report' && item.label === '生成统计报告')?.path ?? ''
)
const heartbeatLabel = computed(() => {
  const stamp = taskStore.lastProgressAt
  if (!stamp) return '等待引擎回传'
  const diff = Math.max(0, Math.floor((tickNow.value - new Date(stamp).getTime()) / 1000))
  if (diff < 3) return '刚刚更新'
  if (diff < 60) return `${diff} 秒前更新`
  if (diff < 3600) return `${Math.floor(diff / 60)} 分钟前更新`
  return '已超过 1 小时未更新'
})
const heartbeatTone = computed(() => {
  const stamp = taskStore.lastProgressAt
  if (!stamp) return 'info'
  const diff = Math.max(0, Math.floor((tickNow.value - new Date(stamp).getTime()) / 1000))
  if (diff < 10) return 'success'
  if (diff < 45) return 'warning'
  return 'danger'
})
const progressStallWarning = computed(() => {
  if (!currentTask.value || !taskStore.isGenerating) return ''
  const stamp = taskStore.lastProgressAt
  if (!stamp) {
    if (elapsedSeconds.value >= 20) {
      return '引擎已启动超过 20 秒，仍未收到首次进度回传。请检查 Python 运行时、网络或模型接口响应。'
    }
    return ''
  }
  const diff = Math.max(0, Math.floor((tickNow.value - new Date(stamp).getTime()) / 1000))
  if (diff >= 60) {
    return `已 ${diff} 秒未收到新的 Agent 回传，任务可能仍在等待模型响应或外部进程。`
  }
  return ''
})
const stepList = computed(() =>
  taskPhases.value.map((phase, index) => {
    const visualStatus =
      phase.status === 'completed'
        ? 'completed'
        : phase.status === 'running'
          ? 'running'
          : index === runningPhaseIndex.value && currentTask.value
            ? 'current'
            : 'pending'
    return {
      id: phase.id,
      order: index + 1,
      title: phase.name.replace(/^阶段[一二三四]：/, ''),
      subtext: statusTextMap[phase.status],
      status: visualStatus
    }
  })
)
type OutputItem = {
  key: string
  label: string
  path: string
  stage: string
  type: string
  isFinal: boolean
}
const taskOutputItems = computed<OutputItem[]>(() => {
  const task = currentTask.value
  if (!task) return []
  const fromArtifacts = (task.result.artifacts ?? []).map((artifact: TaskArtifact) => ({
    key: `${artifact.stage}:${artifact.path}`,
    label: artifact.label,
    path: artifact.path,
    stage: artifact.stage,
    type: artifact.type,
    isFinal: artifact.isFinal
  }))
  const seen = new Set(fromArtifacts.map((item) => item.path))
  const fromNodes = task.phases.flatMap((phase) =>
    phase.tasks
      .filter((node) => node.outputId && !seen.has(node.outputId))
      .map((node) => ({
        key: `${phase.id}:${node.id}:${node.outputId}`,
        label: node.outputName || node.name,
        path: node.outputId,
        stage: phase.name,
        type: node.outputType,
        isFinal: node.status === 'completed'
      }))
  )
  return [...fromArtifacts, ...fromNodes]
})
const activeNodes = computed(() =>
  taskPhases.value.flatMap((phase) =>
    phase.tasks.map((node) => ({
      ...node,
      phaseName: phase.name
    }))
  )
)

function buildPreflightSteps(): PreflightStep[] {
  return [
    {
      key: 'output',
      label: '检查输出目录',
      description: '确认产出文件地址已经配置',
      status: 'pending',
      message: ''
    },
    {
      key: 'template',
      label: '检查模板文件',
      description: '确认至少存在一个可用模板',
      status: 'pending',
      message: ''
    },
    {
      key: 'agent',
      label: '检查 Agent 配置',
      description: '确认模型连接参数完整且可用',
      status: 'pending',
      message: ''
    },
    {
      key: 'runtime',
      label: '检查运行环境',
      description: '确认本地引擎可以启动',
      status: 'pending',
      message: ''
    }
  ]
}

function wait(ms: number) {
  return new Promise((resolve) => window.setTimeout(resolve, ms))
}

function setPreflightStep(index: number, patch: Partial<PreflightStep>) {
  preflightSteps.value = preflightSteps.value.map((step, stepIndex) =>
    stepIndex === index ? { ...step, ...patch } : step
  )
}

async function runAnimatedPreflight(title: string) {
  if (!title.trim()) {
    ElMessage.warning('请输入项目名称')
    return false
  }

  preflightSteps.value = buildPreflightSteps()
  preflightVisible.value = true
  preflightRunning.value = true

  const checks = [
    {
      ok: () => outputDirConfigured.value,
      success: `输出目录有效：${settingsStore.basic.outputDir}`,
      failure: '未配置产出文件地址，请先到基础设置中选择输出目录。'
    },
    {
      ok: () => templateConfigured.value,
      success: `已配置 ${settingsStore.templates.length} 个模板文件。`,
      failure: '未配置模板文件，请先上传并解析至少一个模板。'
    },
    {
      ok: () => agentConfigured.value && agentAvailable.value,
      success: `Agent 配置可用：${settingsStore.ai.model}`,
      failure: !agentConfigured.value
        ? 'Agent 配置不完整，请补齐 Base URL、API Key 和模型。'
        : 'Agent 连接状态不可用，请重新测试或修复配置。'
    },
    {
      ok: () => canStartGenerate.value,
      success: '运行环境检查通过。',
      failure: engineRuntimeIssue.value || '当前运行环境不可用，无法启动生成任务。'
    }
  ]

  for (const [index, check] of checks.entries()) {
    setPreflightStep(index, { status: 'running', message: '检查中...' })
    await wait(520)
    if (!check.ok()) {
      setPreflightStep(index, { status: 'failed', message: check.failure })
      preflightRunning.value = false
      return false
    }
    setPreflightStep(index, { status: 'success', message: check.success })
    await wait(260)
  }

  preflightRunning.value = false
  await wait(420)
  preflightVisible.value = false
  return true
}

function formatLogTime(value: string) {
  return value.slice(11, 19)
}

function formatDuration(totalSeconds: number) {
  const secondsValue = Math.max(0, Math.floor(totalSeconds))
  const hours = String(Math.floor(secondsValue / 3600)).padStart(2, '0')
  const minutes = String(Math.floor((secondsValue % 3600) / 60)).padStart(2, '0')
  const seconds = String(secondsValue % 60).padStart(2, '0')
  return `${hours}:${minutes}:${seconds}`
}

function nodeStatusText(node: TaskNode) {
  if (node.status === 'running') return `执行中 ${node.progress}%`
  if (node.status === 'completed') return '已生成产物'
  if (node.status === 'failed') return node.error || '执行失败'
  if (node.status === 'stopped') return '已暂停'
  return '等待执行'
}

function canRegenerateNode(node: TaskNode) {
  return Boolean(currentTask.value) && !taskStore.isGenerating && node.status !== 'pending' && canStartGenerate.value
}

async function handleGenerate() {
  const passed = await runAnimatedPreflight(form.title)
  if (!passed) {
    return
  }
  asideCollapsed.value = true
  const started = await taskStore.startTask(form.title.trim(), form.systemType)
  if (started) {
    ElMessage.success('任务已启动')
  }
}

async function handlePause() {
  if (!currentTask.value) {
    ElMessage.warning('当前没有执行中的任务')
    return
  }
  await taskStore.stopCurrentTask()
  ElMessage.warning('任务已暂停')
}

async function handleRetry() {
  if (!currentTask.value) {
    ElMessage.warning('当前没有可重试的任务')
    return
  }
  const passed = await runAnimatedPreflight(currentTask.value.title)
  if (!passed) {
    return
  }
  asideCollapsed.value = true
  const started = await taskStore.retryTask(currentTask.value.id)
  if (started) {
    ElMessage.success('任务已重新启动')
  }
}

function handleCancel() {
  taskStore.cancelTask()
  form.title = ''
  form.systemType = 'web'
  ElMessage.info('任务已重置')
}

async function openPath(targetPath: string | null | undefined, label: string) {
  if (!targetPath) {
    ElMessage.warning(`${label}暂无可用内容`)
    return
  }
  await taskStore.openResultPath(targetPath)
  ElMessage.success(`${label}操作已触发`)
}

function getParentDir(targetPath: string | null | undefined) {
  if (!targetPath) return null
  const normalized = targetPath.replace(/[\\/]+$/, '')
  const index = Math.max(normalized.lastIndexOf('/'), normalized.lastIndexOf('\\'))
  if (index <= 0) return normalized
  return normalized.slice(0, index)
}

async function openArchiveDir() {
  const archiveDir = getParentDir(currentTask.value?.result.archivePath)
  if (!archiveDir) {
    ElMessage.warning('压缩包目录暂无可用内容')
    return
  }
  await openPath(archiveDir, '压缩包目录')
}

async function openArchivePath() {
  if (!currentTask.value?.result.archivePath) {
    ElMessage.warning('压缩包路径暂无可用内容')
    return
  }
  await openArchiveDir()
}

async function openDeliveryManifest() {
  if (!deliveryManifestPath.value) {
    ElMessage.warning('交付清单暂无可用内容')
    return
  }
  artifactDialogMode.value = 'view'
  artifactDialogTitle.value = '查看：交付清单'
  artifactDialogPath.value = deliveryManifestPath.value
  artifactDialogContent.value = ''
  artifactDialogVisible.value = true
  artifactDialogLoading.value = true
  try {
    artifactDialogContent.value = await readTextFile(deliveryManifestPath.value)
  } catch (error) {
    artifactDialogVisible.value = false
    ElMessage.error(error instanceof Error ? error.message : '读取交付清单失败')
    await openPath(deliveryManifestPath.value, '交付清单')
  } finally {
    artifactDialogLoading.value = false
  }
}

async function openGenerationReport() {
  if (!generationReportPath.value) {
    ElMessage.warning('生成统计报告暂无可用内容')
    return
  }
  artifactDialogMode.value = 'view'
  artifactDialogTitle.value = '查看：生成统计报告'
  artifactDialogPath.value = generationReportPath.value
  artifactDialogContent.value = ''
  artifactDialogVisible.value = true
  artifactDialogLoading.value = true
  try {
    artifactDialogContent.value = await readTextFile(generationReportPath.value)
  } catch (error) {
    artifactDialogVisible.value = false
    ElMessage.error(error instanceof Error ? error.message : '读取生成统计报告失败')
    await openPath(generationReportPath.value, '生成统计报告')
  } finally {
    artifactDialogLoading.value = false
  }
}

async function handlePackage() {
  if (!currentTask.value) {
    ElMessage.warning('当前没有可打包任务')
    return
  }
  try {
    packaging.value = true
    await taskStore.packageCurrentTask()
    ElMessage.success('打包路径已生成')
  } catch {
    ElMessage.error('打包失败，请检查产出目录是否存在')
  } finally {
    packaging.value = false
  }
}

async function handleViewNode(node: TaskNode) {
  if (isTextArtifact(node.outputId)) {
    await openArtifactDialog(node, 'view')
    return
  }
  await openPath(node.outputId, `${node.name}查看`)
}

async function handleViewOutputItem(item: OutputItem) {
  if (isTextArtifact(item.path)) {
    artifactDialogMode.value = 'view'
    artifactDialogTitle.value = `查看：${item.label}`
    artifactDialogPath.value = item.path
    artifactDialogContent.value = ''
    artifactDialogVisible.value = true
    artifactDialogLoading.value = true
    try {
      artifactDialogContent.value = await readTextFile(item.path)
    } catch (error) {
      artifactDialogVisible.value = false
      ElMessage.error(error instanceof Error ? error.message : '读取产物失败')
      await openPath(item.path, item.label)
    } finally {
      artifactDialogLoading.value = false
    }
    return
  }
  await openPath(item.path, item.label)
}

async function handleEditNode(node: TaskNode) {
  if (isTextArtifact(node.outputId)) {
    await openArtifactDialog(node, 'edit')
    return
  }
  await openPath(node.outputId, `${node.name}编辑`)
}

function extensionOf(targetPath: string | null | undefined) {
  if (!targetPath) return ''
  const cleanPath = targetPath.split(/[?#]/)[0].toLowerCase()
  const dotIndex = cleanPath.lastIndexOf('.')
  if (dotIndex < 0) return ''
  return cleanPath.slice(dotIndex)
}

function isTextArtifact(targetPath: string | null | undefined) {
  return editableExtensions.has(extensionOf(targetPath))
}

async function openArtifactDialog(node: TaskNode, mode: 'view' | 'edit') {
  if (!node.outputId) return
  artifactDialogMode.value = mode
  artifactDialogTitle.value = `${mode === 'edit' ? '编辑' : '查看'}：${node.outputName || node.name}`
  artifactDialogPath.value = node.outputId
  artifactDialogContent.value = ''
  artifactDialogVisible.value = true
  artifactDialogLoading.value = true
  try {
    artifactDialogContent.value = await readTextFile(node.outputId)
  } catch (error) {
    artifactDialogVisible.value = false
    ElMessage.error(error instanceof Error ? error.message : '读取产物失败')
    await openPath(node.outputId, node.name)
  } finally {
    artifactDialogLoading.value = false
  }
}

async function saveArtifactContent() {
  if (!artifactDialogPath.value) return
  artifactSaving.value = true
  try {
    await writeTextFile(artifactDialogPath.value, artifactDialogContent.value)
    ElMessage.success('产物内容已保存')
    artifactDialogVisible.value = false
  } catch (error) {
    ElMessage.error(error instanceof Error ? error.message : '保存产物失败')
  } finally {
    artifactSaving.value = false
  }
}

async function handleRegenerateNode(node: TaskNode) {
  if (!currentTask.value) {
    ElMessage.warning('当前没有可重生成的任务')
    return
  }
  try {
    await ElMessageBox.confirm(
      `将从「${node.name}」所在阶段开始重新生成，并保留未受影响阶段的已有产物。是否继续？`,
      '重新生成确认',
      {
        confirmButtonText: '继续重生成',
        cancelButtonText: '取消',
        type: 'warning'
      }
    )
    const started = await taskStore.regenerateFromNode(node.id)
    if (started) {
      ElMessage.success('已启动局部重新生成')
    }
  } catch {
    // ignore
  }
}

function goToTemplates() {
  router.push('/settings/templates')
}

function goToAgent() {
  router.push('/settings/ai')
}

function goToSystem() {
  router.push('/settings/system')
}

onMounted(() => {
  tickTimer = window.setInterval(() => {
    tickNow.value = Date.now()
  }, 1000)
})

onBeforeUnmount(() => {
  if (tickTimer !== null) {
    window.clearInterval(tickTimer)
    tickTimer = null
  }
})
</script>

<template>
  <section class="dashboard-page" :class="{ 'aside-collapsed': asideCollapsed, 'has-task': Boolean(currentTask) }">
    <aside class="dashboard-aside">
      <div class="aside-panel">
        <div class="aside-head">
          <div class="section-title">
            <el-icon>
              <Tools />
            </el-icon>
            <span>基础配置</span>
          </div>
          <el-button circle size="small" @click="asideCollapsed = !asideCollapsed">
            <el-icon>
              <ArrowRight v-if="asideCollapsed" />
              <ArrowLeft v-else />
            </el-icon>
          </el-button>
        </div>

        <div v-show="!asideCollapsed" class="config-card">
          <div class="config-head">
            <div class="config-icon"><el-icon>
                <FolderOpened />
              </el-icon></div>
            <span>输出目录</span>
          </div>
          <div class="config-body path-text">{{ settingsStore.basic.outputDir || '未配置输出目录' }}</div>
          <div class="config-tail">
            <el-button link type="primary" @click="router.push('/settings/basic')">前往设置</el-button>
          </div>
        </div>

        <div v-show="!asideCollapsed" class="config-card">
          <div class="config-head">
            <div class="config-icon"><el-icon>
                <Document />
              </el-icon></div>
            <span>模板状态</span>
          </div>
          <div class="status-row">
            <el-icon class="status-icon success">
              <CircleCheck />
            </el-icon>
            <strong :class="templateConfigured ? 'success-text' : 'warning-text'">
              {{ templateConfigured ? '已配置' : '未配置' }}
            </strong>
          </div>
          <div class="config-tail">
            <el-button link type="primary" @click="goToTemplates">
              前往设置
              <el-icon>
                <ArrowRight />
              </el-icon>
            </el-button>
          </div>
        </div>

        <div v-show="!asideCollapsed" class="config-card">
          <div class="config-head">
            <div class="config-icon"><el-icon>
                <Cpu />
              </el-icon></div>
            <span>Agent状态</span>
          </div>
          <div class="status-row">
            <el-icon class="status-icon success">
              <CircleCheck />
            </el-icon>
            <strong :class="agentConfigured ? 'success-text' : 'warning-text'">
              {{ agentConfigured ? '已配置' : '未配置' }}
            </strong>
          </div>
          <div class="config-tail">
            <el-button link type="primary" @click="goToAgent">
              前往Agent设置
              <el-icon>
                <ArrowRight />
              </el-icon>
            </el-button>
          </div>
        </div>

        <div v-show="!asideCollapsed" class="config-card">
          <div class="config-head">
            <div class="config-icon"><el-icon>
                <CollectionTag />
              </el-icon></div>
            <span>项目类型</span>
          </div>
          <div class="project-type-switch">
            <button v-for="option in systemTypeOptions" :key="option.value" type="button" class="type-pill"
              :class="{ active: form.systemType === option.value }" @click="form.systemType = option.value">
              <el-icon>
                <component :is="option.icon" />
              </el-icon>
              <span>{{ option.label }}</span>
            </button>
          </div>
        </div>
      </div>
    </aside>

    <div class="dashboard-main">
      <div class="top-action-bar">
        <el-input v-model="form.title" class="project-input" placeholder="请输入项目名称" clearable />
        <el-button class="action-btn primary" :loading="taskStore.isGenerating" :disabled="taskStore.isGenerating"
          @click="handleGenerate">
          <el-icon>
            <VideoPlay />
          </el-icon>
          <span>开始生成</span>
        </el-button>
        <el-button class="action-btn" :disabled="!taskStore.isGenerating" @click="handlePause">
          <el-icon>
            <VideoPause />
          </el-icon>
          <span>暂停</span>
        </el-button>
        <el-button class="action-btn" :disabled="!canRetryCurrentTask" @click="handleRetry">
          <el-icon>
            <RefreshRight />
          </el-icon>
          <span>重试</span>
        </el-button>
        <el-button class="action-btn danger" @click="handleCancel">
          <el-icon>
            <CircleClose />
          </el-icon>
          <span>取消</span>
        </el-button>
      </div>

      <div v-if="engineRuntimeIssue" class="engine-runtime-alert">
        <div class="engine-runtime-copy">
          <el-icon>
            <WarningFilled />
          </el-icon>
          <span>{{ engineRuntimeIssue }}</span>
        </div>
        <el-button text type="primary" @click="goToSystem">查看安装指引</el-button>
      </div>

      <div v-else-if="generationPreflightIssues.length" class="engine-runtime-alert preflight-alert">
        <div class="engine-runtime-copy">
          <el-icon>
            <WarningFilled />
          </el-icon>
          <span>生成前还有 {{ generationPreflightIssues.length }} 项配置待完善：{{ generationPreflightIssues[0] }}</span>
        </div>
        <el-button text type="primary" @click="goToSystem">查看配置</el-button>
      </div>

      <div class="content-card process-card">
        <div class="section-title-row">
          <div class="section-title large">
            <el-icon>
              <Promotion />
            </el-icon>
            <span>项目执行流程</span>
          </div>
          <div class="header-actions">
            <el-tag :type="heartbeatTone as any" effect="plain">{{ heartbeatLabel }}</el-tag>
            <el-button class="console-btn" @click="consoleVisible = true">
              <el-icon>
                <Monitor />
              </el-icon>
              <span>执行控制台</span>
            </el-button>
          </div>
        </div>

        <template v-if="currentTask">
          <div class="process-summary-grid">
            <div class="summary-card accent">
              <span class="summary-label">当前任务</span>
              <strong>{{ currentPhaseTitle }}</strong>
              <p>{{ latestAgentMessage }}</p>
            </div>
            <div class="summary-card">
              <span class="summary-label">总体进度</span>
              <strong>{{ totalPercent }}%</strong>
              <p>{{ currentTask.title }}</p>
            </div>
            <div class="summary-card">
              <span class="summary-label">预计剩余</span>
              <strong>{{ estimatedRemain }}</strong>
              <p>已运行 {{ elapsedLabel }}</p>
            </div>
            <div class="summary-card">
              <span class="summary-label">最近回传</span>
              <strong>{{ heartbeatLabel }}</strong>
              <p>{{ taskStore.progressFeed.length }} 条执行消息</p>
            </div>
          </div>

          <div v-if="progressStallWarning" class="progress-stall-alert">
            <el-icon>
              <WarningFilled />
            </el-icon>
            <span>{{ progressStallWarning }}</span>
          </div>

          <div class="process-workspace">
            <div class="execution-flow-panel">
              <div class="flow-overview">
                <div class="progress-ring" :style="{ '--progress': `${totalPercent}%` }">
                  <div class="progress-ring-inner">
                    <strong>{{ totalPercent }}%</strong>
                    <span>总进度</span>
                  </div>
                </div>
                <div>
                  <strong>{{ currentPhaseTitle }}</strong>
                  <p>已运行 {{ elapsedLabel }}，预计剩余 {{ estimatedRemain }}</p>
                </div>
              </div>

              <div class="step-track vertical" v-if="stepList.length">
                <template v-for="(step, index) in stepList" :key="step.id">
                  <div class="step-item" :class="step.status">
                    <div class="step-badge">
                      <el-icon v-if="step.status === 'completed'">
                        <Check />
                      </el-icon>
                      <span v-else>{{ step.order }}</span>
                    </div>
                    <div class="step-copy">
                      <div class="step-title">{{ step.title }}</div>
                      <div class="step-subtext">{{ step.subtext }}</div>
                    </div>
                  </div>
                  <div v-if="index < stepList.length - 1" class="step-line"
                    :class="{ solid: step.status === 'completed' || step.status === 'running' }" />
                </template>
              </div>

              <div class="task-switch-list">
                <button v-for="node in activeNodes" :key="node.id" type="button" class="task-switch-item"
                  :class="node.status" :disabled="!canRegenerateNode(node)" @click="handleRegenerateNode(node)">
                  <span>{{ node.id }}</span>
                  <strong>{{ node.name }}</strong>
                  <small>{{ nodeStatusText(node) }}</small>
                </button>
              </div>
            </div>

            <div class="agent-dialog-panel">
              <div class="progress-log-head">
                <div class="current-task-title">
                  <span class="muted">Agent返回：</span>
                  <strong>{{ latestAgentMessage }}</strong>
                </div>
                <div class="eta">
                  <el-icon>
                    <Timer />
                  </el-icon>
                  <span>{{ heartbeatLabel }}</span>
                </div>
              </div>

              <div class="log-list">
                <div v-for="(log, index) in liveLogs" :key="`${log.time}-${index}`" class="log-item" :class="log.tone">
                  <div class="log-mark">
                    <el-icon>
                      <CircleCheck v-if="log.tone === 'success'" />
                      <WarningFilled v-else-if="log.tone === 'danger'" />
                      <Loading v-else />
                    </el-icon>
                  </div>
                  <div class="log-time">{{ formatLogTime(log.time) }}</div>
                  <div class="log-body">
                    <div class="log-text">{{ log.message }}</div>
                    <pre v-if="log.content" class="agent-content">{{ log.content }}</pre>
                    <button v-if="log.artifactPath" type="button" class="log-artifact-button"
                      @click="openPath(log.artifactPath, log.artifactLabel || '产物')">
                      查看 {{ log.artifactLabel || '产物' }}
                    </button>
                  </div>
                </div>
                <div v-if="!liveLogs.length" class="log-item muted">
                  <div class="log-mark"><el-icon>
                      <Clock />
                    </el-icon></div>
                  <div class="log-time">--:--:--</div>
                  <div class="log-body">
                    <div class="log-text">等待启动任务后显示实时执行日志</div>
                  </div>
                </div>
              </div>
            </div>

          </div>
        </template>

        <div v-else class="process-empty">
          <el-empty description="开始生成后，这里会实时展示执行阶段、Agent返回和各节点产物。" :image-size="92" />
        </div>
      </div>

      <Transition name="result-slide">
        <div v-if="showResultSection" class="content-card result-section">
          <div class="section-title large">
            <el-icon>
              <DocumentChecked />
            </el-icon>
            <span>执行结果</span>
          </div>

          <div class="result-grid">
            <div class="result-card">
              <div class="result-head">
                <el-icon>
                  <Link />
                </el-icon>
                <span>项目链接</span>
              </div>
              <button type="button" class="result-link-button" :disabled="!currentTask?.result.previewUrl"
                @click="openPath(currentTask?.result.previewUrl, '项目链接')">
                {{ resultLinkLabel }}
              </button>
              <div class="result-tip">点击链接在浏览器中查看项目</div>
            </div>

            <div class="result-card">
              <div class="result-head">
                <el-icon>
                  <Folder />
                </el-icon>
                <span>项目生成文档目录</span>
              </div>
              <button type="button" class="result-link-button result-dir-button"
                :disabled="!currentTask?.result.outputDir" @click="openPath(currentTask?.result.outputDir, '文档目录')">
                {{ resultDirLabel }}
              </button>
              <div class="result-tip">包含所有生成的软著申请文档</div>
              <button v-if="generationReportPath" type="button" class="result-link-button report-button"
                @click="openGenerationReport">
                查看生成统计报告
              </button>
            </div>

            <div class="result-card">
              <div class="result-head">
                <el-icon>
                  <Box />
                </el-icon>
                <span>一键打包</span>
              </div>
              <el-button class="package-btn" type="primary" :disabled="!currentTask" :loading="packaging"
                @click="handlePackage">
                <el-icon>
                  <Download />
                </el-icon>
                <span>一键打包</span>
              </el-button>
              <template v-if="currentTask?.result.archivePath">
                <button type="button" class="result-link-button archive-path-button" @click="openArchivePath">
                  {{ archivePathLabel }}
                </button>
                <button v-if="deliveryManifestPath" type="button" class="result-link-button manifest-button"
                  @click="openDeliveryManifest">
                  查看交付清单
                </button>
                <div class="result-tip">已生成规范压缩包和交付清单，点击地址打开所在目录</div>
              </template>
              <div v-else class="result-tip">点击按钮后生成压缩包和交付清单</div>
            </div>
          </div>

          <div class="artifact-flow-panel result-artifacts">
            <div class="artifact-flow-head">
              <div>
                <strong>任务产物流</strong>
                <p>Agent 生成的文件会在这里汇总，点击文件名可直接查看。</p>
              </div>
              <el-tag type="info" effect="plain">{{ taskOutputItems.length }} 个文件</el-tag>
            </div>

            <div v-if="taskOutputItems.length" class="artifact-flow-list">
              <button v-for="item in taskOutputItems" :key="item.key" type="button" class="artifact-flow-item"
                @click="handleViewOutputItem(item)">
                <span class="artifact-flow-icon">
                  <el-icon>
                    <Document />
                  </el-icon>
                </span>
                <span class="artifact-flow-copy">
                  <strong>{{ item.label }}</strong>
                  <small>{{ item.stage }} · {{ item.path }}</small>
                </span>
                <el-tag v-if="item.isFinal" type="success" size="small" effect="plain">最终</el-tag>
              </button>
            </div>

            <div v-else class="artifact-flow-empty">
              <el-empty description="暂无产出文件。" :image-size="72" />
            </div>
          </div>
        </div>
      </Transition>
    </div>

    <el-dialog v-model="preflightVisible" title="环境检测中..." width="520px" top="12vh"
      :close-on-click-modal="!preflightRunning" :show-close="!preflightRunning" class="preflight-dialog">
      <div class="preflight-steps">
        <div v-for="step in preflightSteps" :key="step.key" class="preflight-step" :class="step.status">
          <span class="preflight-icon">
            <el-icon>
              <Loading v-if="step.status === 'running'" />
              <CircleCheck v-else-if="step.status === 'success'" />
              <WarningFilled v-else-if="step.status === 'failed'" />
              <Clock v-else />
            </el-icon>
          </span>
          <span class="preflight-copy">
            <strong>{{ step.label }}</strong>
            <small>{{ step.message || step.description }}</small>
          </span>
        </div>
      </div>
      <template #footer>
        <el-button :disabled="preflightRunning" @click="preflightVisible = false">关闭</el-button>
      </template>
    </el-dialog>

    <el-dialog v-model="consoleVisible" title="执行控制台" width="760px" top="8vh">
      <div class="console-shell">
        <div class="console-summary">
          <span>当前任务：{{ currentPhaseTitle }}</span>
          <span>总进度：{{ totalPercent }}%</span>
          <span>已运行：{{ elapsedLabel }}</span>
          <span>预计剩余：{{ estimatedRemain }}</span>
        </div>
        <div class="console-log-list">
          <div v-for="(log, index) in liveLogs" :key="`${log.time}-console-${index}`" class="console-log-item">
            <span class="console-log-time">{{ formatLogTime(log.time) }}</span>
            <span class="console-log-text">
              <span>{{ log.message }}</span>
              <pre v-if="log.content" class="console-agent-content">{{ log.content }}</pre>
            </span>
          </div>
          <div v-if="!liveLogs.length" class="console-log-item">
            <span class="console-log-time">--:--:--</span>
            <span class="console-log-text">等待启动任务后显示实时执行日志</span>
          </div>
        </div>
      </div>
    </el-dialog>

    <el-dialog v-model="artifactDialogVisible" :title="artifactDialogTitle" width="860px" top="6vh"
      class="artifact-editor-dialog">
      <div class="artifact-editor">
        <div class="artifact-path">{{ artifactDialogPath }}</div>
        <el-skeleton v-if="artifactDialogLoading" :rows="8" animated />
        <el-input v-else v-model="artifactDialogContent" type="textarea" :readonly="artifactDialogMode === 'view'"
          :autosize="{ minRows: 18, maxRows: 26 }" spellcheck="false" class="artifact-editor-input" />
      </div>
      <template #footer>
        <el-button @click="artifactDialogVisible = false">关闭</el-button>
        <el-button v-if="artifactDialogMode === 'edit'" type="primary" :loading="artifactSaving"
          :disabled="artifactDialogLoading" @click="saveArtifactContent">
          保存修改
        </el-button>
      </template>
    </el-dialog>
  </section>
</template>

<style scoped>
.dashboard-page {
  display: grid;
  grid-template-columns: 300px minmax(0, 1fr);
  gap: 18px;
  height: 100%;
  overflow: hidden;
  transition: grid-template-columns 0.45s cubic-bezier(0.22, 1, 0.36, 1);
}

.dashboard-page.aside-collapsed {
  grid-template-columns: 64px minmax(0, 1fr);
}

.dashboard-aside {
  min-width: 0;
  min-height: 0;
}

.aside-panel,
.content-card,
.top-action-bar {
  background: #ffffff;
  border: 1px solid #e5e7eb;
  border-radius: 10px;
  box-shadow: 0 1px 2px rgba(15, 23, 42, 0.04);
}

.aside-panel {
  padding: 18px;
  display: flex;
  flex-direction: column;
  gap: 18px;
  height: 100%;
  overflow: auto;
  transition: padding 0.32s ease, gap 0.32s ease;
}

.aside-collapsed .aside-panel {
  padding: 14px 10px;
  align-items: center;
  overflow: hidden;
}

.aside-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.aside-collapsed .aside-head {
  flex-direction: column;
}

.aside-collapsed .section-title span {
  display: none;
}

.section-title {
  display: flex;
  align-items: center;
  gap: 10px;
  font-size: 15px;
  font-weight: 700;
  color: #1f2937;
}

.section-title :deep(.el-icon) {
  color: #1f73ff;
}

.section-title.large {
  margin-bottom: 16px;
  font-size: 16px;
}

.section-title-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  margin-bottom: 16px;
}

.section-title-row .section-title.large {
  margin-bottom: 0;
}

.header-actions {
  display: flex;
  align-items: center;
  gap: 12px;
}

.console-btn {
  flex-shrink: 0;
  border-radius: 8px;
}

.config-card {
  padding: 14px 16px;
  border-radius: 8px;
  border: 1px solid #e5e7eb;
  background: #ffffff;
}

.config-head {
  display: flex;
  align-items: center;
  gap: 10px;
  color: #334155;
  font-weight: 700;
}

.config-icon {
  width: 30px;
  height: 30px;
  display: grid;
  place-items: center;
  border-radius: 8px;
  background: #f3f4f6;
  color: #2563eb;
}

.config-body {
  margin-top: 14px;
  font-size: 15px;
  line-height: 1.65;
  color: #334155;
}

.config-tail {
  margin-top: 10px;
}

.config-tail .el-button {
  padding: 0;
  font-weight: 600;
}

.path-text {
  word-break: break-all;
}

.status-row {
  margin-top: 16px;
  display: flex;
  align-items: center;
  gap: 10px;
}

.status-icon.success {
  color: #22c55e;
}

.success-text {
  color: #16a34a;
}

.warning-text {
  color: #f59e0b;
}

.project-type-switch {
  margin-top: 16px;
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
  padding: 4px;
  border-radius: 8px;
  background: #f9fafb;
  border: 1px solid #e5e7eb;
}

.type-pill {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  height: 42px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: #475569;
  font-size: 15px;
  font-weight: 600;
  cursor: pointer;
  transition: all 0.2s ease;
}

.type-pill.active {
  background: #2563eb;
  color: #fff;
  box-shadow: none;
}

.dashboard-main {
  display: grid;
  grid-template-rows: auto auto minmax(0, 1fr) auto;
  gap: 18px;
  min-height: 0;
  overflow: hidden;
}

.top-action-bar {
  padding: 22px;
  display: grid;
  grid-template-columns: minmax(260px, 1fr) repeat(4, auto);
  gap: 16px;
  align-items: center;
  flex-shrink: 0;
}

.engine-runtime-alert {
  margin-top: -4px;
  padding: 12px 16px;
  border-radius: 8px;
  border: 1px solid #fecaca;
  background: #fff7ed;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
}

.engine-runtime-alert.preflight-alert {
  border-color: #fde68a;
  background: #fffbeb;
}

.engine-runtime-copy {
  display: flex;
  align-items: center;
  gap: 10px;
  color: #9a3412;
  line-height: 1.6;
}

.engine-runtime-copy :deep(.el-icon) {
  color: #f97316;
}

.project-input :deep(.el-input__wrapper) {
  height: 50px;
  border-radius: 8px;
  box-shadow: inset 0 0 0 1px #d1d5db;
}

.action-btn {
  min-width: 138px;
  height: 50px;
  border-radius: 8px;
  border-color: #d7deea;
  color: #334155;
  font-size: 15px;
  font-weight: 700;
}

.action-btn.primary {
  border-color: #2563eb;
  background: #2563eb;
  color: #fff;
}

.action-btn.danger {
  border-color: #ff8e92;
  color: #ff4d4f;
}

.content-card {
  padding: 20px 22px;
  min-height: 0;
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

.process-card {
  min-height: 0;
  height: 100%;
  transition: min-height 0.55s cubic-bezier(0.22, 1, 0.36, 1);
}

.has-task .process-card {
  min-height: 0;
}

.process-empty {
  flex: 1;
  min-height: 420px;
  display: grid;
  place-items: center;
}

.process-summary-grid {
  display: grid;
  grid-template-columns: minmax(220px, 1.35fr) repeat(3, minmax(120px, 0.65fr));
  gap: 10px;
  align-items: stretch;
  flex-shrink: 0;
}

.summary-card {
  padding: 10px 12px;
  border-radius: 8px;
  border: 1px solid #e5e7eb;
  background: #fcfdff;
  min-width: 0;
}

.summary-card.accent {
  background: linear-gradient(135deg, #eff6ff 0%, #f8fbff 100%);
  border-color: #bfdbfe;
}

.summary-card strong {
  display: block;
  margin-top: 4px;
  font-size: 16px;
  color: #0f172a;
  line-height: 1.25;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.summary-card p {
  margin: 4px 0 0;
  color: #64748b;
  font-size: 12px;
  line-height: 1.35;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}

.summary-label {
  font-size: 13px;
  color: #64748b;
}

.progress-stall-alert {
  margin-top: 10px;
  padding: 10px 12px;
  display: flex;
  align-items: center;
  gap: 8px;
  border-radius: 8px;
  border: 1px solid #fed7aa;
  background: #fff7ed;
  color: #9a3412;
  font-size: 13px;
  line-height: 1.6;
}

.progress-stall-alert :deep(.el-icon) {
  color: #f97316;
}

.step-track {
  display: flex;
  align-items: center;
  gap: 10px;
  overflow-x: auto;
  padding: 14px 4px;
  flex-shrink: 0;
}

.step-item {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
  transition: transform 0.2s ease, opacity 0.2s ease;
}

.step-badge {
  width: 44px;
  height: 44px;
  flex-shrink: 0;
  display: grid;
  place-items: center;
  border-radius: 999px;
  border: 2px solid #cbd5e1;
  background: #fff;
  color: #64748b;
  font-weight: 700;
}

.step-item.completed .step-badge,
.step-item.running .step-badge,
.step-item.current .step-badge {
  border-color: #2563eb;
  background: #2563eb;
  color: #fff;
}

.step-item.running .step-badge {
  animation: activeStepPulse 1.6s ease-in-out infinite;
}

.step-copy {
  min-width: 88px;
}

.step-title {
  font-size: 15px;
  font-weight: 700;
  color: #1f2937;
}

.step-subtext {
  margin-top: 4px;
  font-size: 13px;
  color: #64748b;
}

.step-item.running .step-subtext,
.step-item.current .step-subtext {
  color: #2563eb;
}

.step-line {
  width: 72px;
  height: 0;
  flex-shrink: 0;
  border-top: 2px dashed #cbd5e1;
}

.step-line.solid {
  border-top-style: solid;
  border-top-color: #2563eb;
}

.process-workspace {
  display: grid;
  grid-template-columns: minmax(360px, 0.9fr) minmax(420px, 1.1fr);
  gap: 14px;
  flex: 1;
  min-height: 0;
}

.execution-flow-panel,
.agent-dialog-panel {
  min-width: 0;
  min-height: 0;
  overflow: hidden;
  display: flex;
  flex-direction: column;
  padding: 14px;
  border-radius: 8px;
  border: 1px solid #e5e7eb;
  background: #ffffff;
}

.flow-overview {
  display: grid;
  grid-template-columns: 96px minmax(0, 1fr);
  gap: 14px;
  align-items: center;
  padding-bottom: 14px;
  border-bottom: 1px solid #edf2f7;
}

.flow-overview strong {
  display: block;
  color: #1f2937;
  font-size: 16px;
}

.flow-overview p {
  margin: 6px 0 0;
  color: #64748b;
  font-size: 13px;
}

.step-track.vertical {
  flex-direction: column;
  align-items: stretch;
  gap: 0;
  overflow: visible;
  padding: 14px 0;
}

.step-track.vertical .step-item {
  min-height: 48px;
}

.step-track.vertical .step-line {
  width: 0;
  height: 18px;
  margin-left: 22px;
  border-top: 0;
  border-left: 2px dashed #cbd5e1;
}

.step-track.vertical .step-line.solid {
  border-left-color: #2563eb;
  border-left-style: solid;
}

.task-switch-list {
  display: grid;
  gap: 8px;
  overflow: auto;
  min-height: 0;
  padding-right: 2px;
}

.task-switch-item {
  display: grid;
  grid-template-columns: 42px minmax(0, 1fr);
  grid-template-areas:
    "id name"
    "id meta";
  gap: 2px 10px;
  align-items: center;
  padding: 10px 12px;
  border-radius: 8px;
  border: 1px solid #e2e8f0;
  background: #f8fafc;
  color: #334155;
  text-align: left;
  cursor: pointer;
}

.task-switch-item:disabled {
  cursor: default;
}

.task-switch-item.running {
  border-color: #93c5fd;
  background: #eff6ff;
  animation: activeTaskPulse 1.5s ease-in-out infinite;
}

.task-switch-item.completed {
  border-color: #bbf7d0;
  background: #f7fef9;
}

.task-switch-item span {
  grid-area: id;
  width: 34px;
  height: 34px;
  display: grid;
  place-items: center;
  border-radius: 8px;
  background: #fff;
  color: #2563eb;
  font-weight: 700;
}

.task-switch-item strong {
  grid-area: name;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 14px;
}

.task-switch-item small {
  grid-area: meta;
  color: #64748b;
}

.agent-dialog-panel .log-list {
  margin-top: 12px;
}

.progress-panel {
  display: grid;
  grid-template-columns: 118px minmax(0, 1fr);
  gap: 14px;
  padding: 14px;
  border-radius: 8px;
  border: 1px solid #e5e7eb;
  background: #ffffff;
  min-height: 0;
  overflow: hidden;
}

.progress-circle-block {
  display: grid;
  place-items: center;
}

.progress-ring {
  --progress: 0%;
  width: 96px;
  height: 96px;
  border-radius: 999px;
  background: conic-gradient(#2563eb var(--progress), #e5e7eb 0);
  display: grid;
  place-items: center;
  transition: background 0.35s ease;
}

.progress-ring-inner {
  width: 74px;
  height: 74px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  border-radius: 999px;
  background: #fff;
  color: #334155;
}

.progress-ring-inner strong {
  font-size: 22px;
  line-height: 1;
}

.progress-ring-inner span {
  margin-top: 6px;
  font-size: 12px;
  color: #64748b;
}

.progress-log-block {
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.progress-log-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding-bottom: 10px;
  border-bottom: 1px solid #edf2f7;
  flex-shrink: 0;
}

.current-task-title {
  font-size: 15px;
  color: #1f2937;
  min-width: 0;
}

.muted {
  color: #64748b;
}

.eta {
  display: flex;
  align-items: center;
  gap: 8px;
  color: #475569;
  white-space: nowrap;
}

.eta :deep(.el-icon) {
  color: #64748b;
}

.log-list {
  margin-top: 10px;
  display: flex;
  flex-direction: column;
  gap: 12px;
  flex: 1;
  min-height: 0;
  overflow-y: auto;
}

.artifact-flow-panel {
  min-width: 0;
  min-height: 0;
  overflow: hidden;
  display: flex;
  flex-direction: column;
  padding: 14px;
  border-radius: 8px;
  border: 1px solid #e5e7eb;
  background: #ffffff;
}

.artifact-flow-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding-bottom: 12px;
  border-bottom: 1px solid #edf2f7;
}

.artifact-flow-head strong {
  display: block;
  color: #1f2937;
  font-size: 15px;
}

.artifact-flow-head p {
  margin: 4px 0 0;
  color: #64748b;
  font-size: 12px;
  line-height: 1.5;
}

.artifact-flow-list {
  margin-top: 12px;
  display: flex;
  flex-direction: column;
  gap: 10px;
  overflow: auto;
  min-height: 0;
}

.artifact-flow-item {
  width: 100%;
  display: grid;
  grid-template-columns: 34px minmax(0, 1fr) auto;
  align-items: center;
  gap: 10px;
  padding: 10px 12px;
  border-radius: 8px;
  border: 1px solid #e2e8f0;
  background: #f8fafc;
  text-align: left;
  cursor: pointer;
}

.artifact-flow-item:hover {
  border-color: #93c5fd;
  background: #eff6ff;
}

.artifact-flow-icon {
  width: 34px;
  height: 34px;
  display: grid;
  place-items: center;
  border-radius: 8px;
  background: #ffffff;
  color: #2563eb;
}

.artifact-flow-copy {
  min-width: 0;
}

.artifact-flow-copy strong,
.artifact-flow-copy small {
  display: block;
  overflow: hidden;
  text-overflow: ellipsis;
}

.artifact-flow-copy strong {
  color: #1f2937;
  font-size: 14px;
  white-space: nowrap;
}

.artifact-flow-copy small {
  margin-top: 4px;
  color: #64748b;
  font-size: 12px;
  white-space: nowrap;
}

.artifact-flow-empty {
  flex: 1;
  min-height: 240px;
  display: grid;
  place-items: center;
}

.log-item {
  display: grid;
  grid-template-columns: 22px 70px minmax(0, 1fr);
  gap: 10px;
  align-items: start;
  font-size: 14px;
  color: #334155;
  animation: logItemIn 0.22s ease both;
}

.log-mark {
  display: grid;
  place-items: center;
}

.log-item.success .log-mark {
  color: #22c55e;
}

.log-item.primary .log-mark {
  color: #2563eb;
}

.log-item.danger .log-mark {
  color: #ef4444;
}

.log-item.muted .log-mark,
.log-item.muted .log-time,
.log-item.muted .log-text {
  color: #94a3b8;
}

.log-time {
  padding-top: 1px;
  color: #64748b;
  font-variant-numeric: tabular-nums;
}

.log-body {
  min-width: 0;
}

.log-text {
  line-height: 1.45;
}

.agent-content {
  margin: 8px 0 0;
  max-height: 180px;
  overflow: auto;
  padding: 10px 12px;
  border-radius: 8px;
  border: 1px solid #dbeafe;
  background:
    linear-gradient(180deg, rgba(239, 246, 255, 0.9), rgba(248, 250, 252, 0.94));
  color: #1e293b;
  font-family: "JetBrains Mono", Consolas, monospace;
  font-size: 12px;
  line-height: 1.65;
  white-space: pre-wrap;
  word-break: break-word;
}

.log-artifact-button {
  margin-top: 8px;
  padding: 0;
  border: 0;
  background: transparent;
  color: #2563eb;
  font-size: 13px;
  font-weight: 700;
  cursor: pointer;
}

.log-artifact-button:hover {
  color: #1d4ed8;
}

.result-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 16px;
  flex-shrink: 0;
  align-items: stretch;
}

.result-card {
  padding: 16px;
  border-radius: 8px;
  border: 1px solid #e5e7eb;
  background: #ffffff;
  display: flex;
  flex-direction: column;
  gap: 8px;
  min-height: 0;
}

.result-head {
  display: flex;
  align-items: center;
  gap: 10px;
  font-size: 15px;
  font-weight: 700;
  color: #1f2937;
}

.result-head :deep(.el-icon) {
  color: #475569;
}

.result-tip {
  font-size: 13px;
  color: #64748b;
  line-height: 1.5;
}

.package-btn {
  width: 100%;
  height: 44px;
  border-radius: 8px;
}

.result-link-button {
  padding: 0;
  border: 0;
  background: transparent;
  color: #2563eb;
  text-align: left;
  font-size: 14px;
  line-height: 1.6;
  word-break: break-all;
  cursor: pointer;
}

.result-link-button:disabled {
  color: #9ca3af;
  cursor: not-allowed;
}

.result-dir-button,
.archive-path-button,
.manifest-button,
.report-button {
  width: 100%;
}

.manifest-button,
.report-button {
  margin-top: 2px;
  font-weight: 700;
}

.console-shell {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.console-summary {
  display: flex;
  gap: 16px;
  flex-wrap: wrap;
  padding-bottom: 12px;
  border-bottom: 1px solid #e5e7eb;
  color: #4b5563;
}

.console-log-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
  max-height: 420px;
  overflow: auto;
  padding-right: 4px;
}

.console-log-item {
  display: grid;
  grid-template-columns: 82px minmax(0, 1fr);
  gap: 12px;
  padding: 10px 12px;
  border-radius: 8px;
  background: #f9fafb;
}

@keyframes activeStepPulse {
  0% {
    box-shadow: 0 0 0 0 rgba(37, 99, 235, 0.28);
  }

  70% {
    box-shadow: 0 0 0 8px rgba(37, 99, 235, 0);
  }

  100% {
    box-shadow: 0 0 0 0 rgba(37, 99, 235, 0);
  }
}

@keyframes logItemIn {
  from {
    opacity: 0;
    transform: translateY(4px);
  }

  to {
    opacity: 1;
    transform: translateY(0);
  }
}

@keyframes nodeRunningIn {
  from {
    box-shadow: 0 0 0 rgba(37, 99, 235, 0);
  }

  to {
    box-shadow: 0 6px 16px rgba(37, 99, 235, 0.08);
  }
}

@keyframes activeTaskPulse {
  0% {
    box-shadow: 0 0 0 0 rgba(37, 99, 235, 0.18);
  }

  70% {
    box-shadow: 0 0 0 8px rgba(37, 99, 235, 0);
  }

  100% {
    box-shadow: 0 0 0 0 rgba(37, 99, 235, 0);
  }
}

@keyframes resultDockIn {
  from {
    opacity: 0;
    transform: translate(34px, 42px) scale(0.98);
  }

  to {
    opacity: 1;
    transform: translate(0, 0) scale(1);
  }
}

.console-log-time {
  color: #6b7280;
  font-variant-numeric: tabular-nums;
}

.console-log-text {
  color: #1f2937;
}

.console-agent-content {
  margin: 6px 0 0;
  max-height: 120px;
  overflow: auto;
  padding: 8px 10px;
  border-radius: 8px;
  background: #ffffff;
  border: 1px solid #e5e7eb;
  color: #334155;
  font-family: "JetBrains Mono", Consolas, monospace;
  font-size: 12px;
  line-height: 1.6;
  white-space: pre-wrap;
  word-break: break-word;
}

.artifact-editor {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.artifact-path {
  padding: 10px 12px;
  border-radius: 8px;
  background: #f8fafc;
  border: 1px solid #e5e7eb;
  color: #475569;
  font-size: 13px;
  line-height: 1.6;
  word-break: break-all;
}

.artifact-editor-input :deep(.el-textarea__inner) {
  font-family: "JetBrains Mono", Consolas, monospace;
  font-size: 13px;
  line-height: 1.7;
  border-radius: 8px;
}

.preflight-steps {
  display: grid;
  gap: 12px;
}

.preflight-step {
  display: grid;
  grid-template-columns: 36px minmax(0, 1fr);
  gap: 12px;
  align-items: center;
  padding: 12px;
  border-radius: 8px;
  border: 1px solid #e5e7eb;
  background: #f8fafc;
  transition: transform 0.25s ease, border-color 0.25s ease, background 0.25s ease;
}

.preflight-step.running {
  border-color: #93c5fd;
  background: #eff6ff;
  transform: translateX(4px);
}

.preflight-step.success {
  border-color: #bbf7d0;
  background: #f7fef9;
}

.preflight-step.failed {
  border-color: #fecaca;
  background: #fff7ed;
}

.preflight-icon {
  width: 36px;
  height: 36px;
  display: grid;
  place-items: center;
  border-radius: 999px;
  background: #ffffff;
  color: #64748b;
}

.preflight-step.running .preflight-icon {
  color: #2563eb;
}

.preflight-step.success .preflight-icon {
  color: #16a34a;
}

.preflight-step.failed .preflight-icon {
  color: #dc2626;
}

.preflight-copy {
  min-width: 0;
}

.preflight-copy strong,
.preflight-copy small {
  display: block;
}

.preflight-copy strong {
  color: #1f2937;
  font-size: 14px;
}

.preflight-copy small {
  margin-top: 4px;
  color: #64748b;
  line-height: 1.5;
}

.result-section {
  animation: resultDockIn 0.58s cubic-bezier(0.22, 1, 0.36, 1);
}

.result-slide-enter-active,
.result-slide-leave-active {
  transition: opacity 0.36s ease, transform 0.58s cubic-bezier(0.22, 1, 0.36, 1);
}

.result-slide-enter-from,
.result-slide-leave-to {
  opacity: 0;
  transform: translate(34px, 42px) scale(0.98);
}

@media (max-width: 1480px) {
  .process-workspace {
    grid-template-columns: 1fr;
  }
}

@media (max-width: 1280px) {
  .dashboard-page {
    grid-template-columns: 1fr;
    overflow: auto;
    padding-right: 2px;
  }

  .dashboard-main {
    overflow: visible;
    grid-template-rows: auto auto auto auto;
  }

  .aside-panel {
    height: auto;
    overflow: visible;
  }

  .process-card {
    min-height: 0;
  }

  .result-grid,
  .process-summary-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

@media (max-width: 980px) {
  .top-action-bar {
    grid-template-columns: 1fr 1fr;
  }

  .project-input {
    grid-column: 1 / -1;
  }

  .progress-panel {
    grid-template-columns: 1fr;
    height: auto;
  }

  .engine-runtime-alert,
  .header-actions {
    flex-direction: column;
    align-items: flex-start;
  }

  .progress-circle-block {
    justify-items: start;
  }

  .result-grid,
  .process-summary-grid {
    grid-template-columns: 1fr;
  }
}

@media (max-width: 720px) {

  .project-type-switch,
  .top-action-bar {
    grid-template-columns: 1fr;
  }

  .action-btn {
    width: 100%;
  }

  .progress-log-head,
  .section-title-row {
    flex-direction: column;
    align-items: flex-start;
  }
}
</style>
