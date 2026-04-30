import { ElMessage } from 'element-plus'
import { defineStore } from 'pinia'
import { computed, ref } from 'vue'

import {
  createTask,
  deleteTask,
  getTask,
  listHistory,
  onEngineError,
  onEngineProgress,
  onEngineResult,
  openPath,
  packageTask,
  retryTask as retryTaskRecord,
  runEngine,
  stopEngine,
  type EngineProgressEvent,
  type EngineTplArg
} from '@/tauri'
import type { BootstrapPayload, SystemType, TaskRecord, TaskStatus, TemplateRecord } from '@/types'

import { useSettingsStore } from './settings'

type ProgressFeedItem = {
  time: string
  stage: string
  step: string
  percent: number
  message: string
  content?: string
  artifactLabel?: string
  artifactPath?: string
  tone: 'success' | 'primary' | 'danger'
}

function appendProgressFeed(
  current: ProgressFeedItem[],
  item: ProgressFeedItem
) {
  const latest = current[current.length - 1]
  if (
    item.content &&
    !item.artifactPath &&
    latest &&
    latest.stage === item.stage &&
    latest.step === item.step &&
    !latest.artifactPath
  ) {
    return [...current.slice(0, -1), { ...latest, ...item }].slice(-40)
  }
  return [...current, item].slice(-40)
}

function canRetryTaskStatus(status: TaskStatus) {
  return status === 'failed' || status === 'stopped'
}

function seedProgressFeedFromTask(task: TaskRecord | null): ProgressFeedItem[] {
  if (!task) return []
  const nodeWithError = task.phases
    .flatMap((phase) => phase.tasks.map((node) => ({ phase, node })))
    .find(({ node }) => Boolean(node.error))

  if (nodeWithError) {
    return [{
      time: task.updatedAt,
      stage: nodeWithError.phase.id,
      step: nodeWithError.node.id,
      percent: nodeWithError.node.progress,
      message: nodeWithError.node.error || '任务已中断',
      tone: task.status === 'failed' ? 'danger' : 'primary'
    }]
  }

  if (task.status === 'running' || task.status === 'pending') {
    return [{
      time: task.updatedAt,
      stage: 'restore',
      step: 'polling',
      percent: 0,
      message: '已恢复任务现场，正在等待引擎继续回传进度',
      tone: 'primary'
    }]
  }

  return []
}

function normalizeTemplateOutputName(template: TemplateRecord) {
  const source = template.displayName?.trim() || template.name
  return source.replace(/\.docx$/i, '')
}

function buildTemplateArgs(templates: TemplateRecord[]): EngineTplArg[] {
  return templates.map((template) => ({
    template_id: template.id,
    template_path: template.path,
    output_filename: normalizeTemplateOutputName(template)
  }))
}

function stagesForNode(nodeId: string) {
  if (nodeId.startsWith('1.')) return ['analysis', 'code', 'image', 'fill', 'export']
  if (nodeId.startsWith('2.')) return ['code', 'image', 'fill', 'export']
  if (nodeId.startsWith('3.')) return ['image', 'export']
  if (nodeId === '4.1') return ['fill', 'export']
  if (nodeId === '4.2') return ['export']
  return ['analysis', 'code', 'image', 'fill', 'export']
}

function phaseIdsForStages(stages: string[]) {
  const ids = new Set<string>()
  stages.forEach((stage) => {
    const phaseId = phaseIdForStage(stage)
    if (phaseId) ids.add(phaseId)
  })
  return ids
}

function markStagesForRerun(task: TaskRecord, stages: string[]) {
  const phaseIds = phaseIdsForStages(stages)
  task.status = 'pending'
  task.completedAt = null
  task.updatedAt = new Date().toISOString()
  task.phases.forEach((phase) => {
    if (!phaseIds.has(phase.id)) return
    phase.status = 'pending'
    phase.tasks.forEach((node) => {
      node.status = 'pending'
      node.progress = 0
      node.error = null
    })
  })
}

function phaseIdForStage(stage: string) {
  switch (stage) {
    case 'analysis':
      return 'phase-1'
    case 'fill':
    case 'export':
      return 'phase-4'
    case 'code':
      return 'phase-2'
    case 'image':
      return 'phase-3'
    default:
      return null
  }
}

function taskIndexForStageStep(stage: string, step: string) {
  switch (stage) {
    case 'analysis':
      if (step === 'functional') return 0
      if (step === 'arch') return 1
      if (step === 'page' || step === 'done') return 2
      return null
    case 'code':
      if (step === 'ui') return 0
      if (step === 'data' || step === 'done') return 1
      return null
    case 'image':
      if (step === 'arch') return 0
      if (step === 'flow') return 1
      if (step === 'screens' || step === 'done') return 2
      return null
    case 'fill':
      return 0
    case 'export':
      return 1
    default:
      return null
  }
}

function applyProgressToTask(task: TaskRecord, event: EngineProgressEvent) {
  task.status = 'running'
  const phaseId = phaseIdForStage(event.stage)
  if (!phaseId) return

  const phase = task.phases.find((item) => item.id === phaseId)
  if (!phase) return

  if (phase.status !== 'completed') {
    phase.status = 'running'
  }

  const targetIndex = taskIndexForStageStep(event.stage, event.step)
  if (targetIndex === null || !phase.tasks[targetIndex]) {
    return
  }

  phase.tasks.forEach((node, index) => {
    if (index < targetIndex && node.status !== 'completed') {
      node.status = 'completed'
      node.progress = 100
      node.error = null
    }
  })

  const targetNode = phase.tasks[targetIndex]
  targetNode.error = null
  if (event.artifactLabel) {
    targetNode.outputName = event.artifactLabel
  }
  if (event.artifactPath) {
    targetNode.outputId = event.artifactPath
  }

  if (event.step === 'done' || event.percent >= 100) {
    targetNode.status = 'completed'
    targetNode.progress = 100
  } else {
    targetNode.status = 'running'
    targetNode.progress = Math.max(targetNode.progress, event.percent)
  }

  if (phase.tasks.every((node) => node.status === 'completed')) {
    phase.status = 'completed'
  }
}

export const useTaskStore = defineStore('tasks', () => {
  const currentTask = ref<TaskRecord | null>(null)
  const history = ref<TaskRecord[]>([])
  const progressFeed = ref<ProgressFeedItem[]>([])
  const lastProgressAt = ref<string | null>(null)
  const isGenerating = computed(
    () => currentTask.value?.status === 'running' || currentTask.value?.status === 'pending'
  )

  let timer: number | null = null
  let listenersSetup = false

  function setupListeners() {
    if (listenersSetup) return
    listenersSetup = true

    onEngineProgress((event) => {
      if (currentTask.value && currentTask.value.id === event.taskId) {
        applyProgressToTask(currentTask.value, event)
        lastProgressAt.value = new Date().toISOString()
        progressFeed.value = appendProgressFeed(progressFeed.value, {
          time: lastProgressAt.value,
          stage: event.stage,
          step: event.step,
          percent: event.percent,
          message: event.message,
          content: event.content,
          artifactLabel: event.artifactLabel,
          artifactPath: event.artifactPath,
          tone: event.artifactPath || event.percent >= 100 || event.step === 'done' ? 'success' : 'primary'
        })
      }
    })

    onEngineResult(async (event) => {
      if (currentTask.value && currentTask.value.id === event.taskId) {
        progressFeed.value = appendProgressFeed(progressFeed.value, {
          time: new Date().toISOString(),
          stage: 'result',
          step: 'done',
          percent: 100,
          message: event.success ? '任务执行完成，结果已写回任务记录' : '任务执行失败',
          tone: event.success ? 'success' : 'danger'
        })
        await loadTask(event.taskId)
        await refreshHistory()
      }
    })

    onEngineError(async (event) => {
      if (currentTask.value && currentTask.value.id === event.taskId) {
        const message = (event.payload as { error?: string })?.error || '未知错误'
        progressFeed.value = appendProgressFeed(progressFeed.value, {
          time: new Date().toISOString(),
          stage: 'error',
          step: 'failed',
          percent: 0,
          message: `引擎执行出错：${message}`,
          tone: 'danger'
        })
        ElMessage.error(`引擎执行出错: ${message}`)
        await loadTask(event.taskId)
        await refreshHistory()
      }
    })
  }

  function hydrate(payload: BootstrapPayload) {
    currentTask.value = payload.currentTask
    history.value = payload.history
    progressFeed.value = seedProgressFeedFromTask(payload.currentTask)
    lastProgressAt.value = null
    setupListeners()
    if (isGenerating.value) {
      startPolling()
    }
  }

  async function refreshHistory() {
    history.value = await listHistory()
  }

  async function launchTask(task: TaskRecord, stages?: string[]) {
    const settingsStore = useSettingsStore()
    const templates = buildTemplateArgs(settingsStore.templates)

    try {
      await runEngine({
        taskId: task.id,
        title: task.title,
        version: 'V1.0',
        brief: '',
        applicant: '',
        developer: '',
        templatePaths: templates,
        stages
      })
      startPolling()
      return true
    } catch (error: unknown) {
      const message = error instanceof Error ? error.message : String(error)
      ElMessage.error(`启动引擎失败: ${message}`)
      await loadTask(task.id)
      await refreshHistory()
      return false
    }
  }

  async function startTask(title: string, systemType: SystemType) {
    setupListeners()
    try {
      progressFeed.value = []
      lastProgressAt.value = null
      const task = await createTask(title, systemType)
      currentTask.value = task
      await refreshHistory()
      return launchTask(task)
    } catch (error: unknown) {
      ElMessage.error(`创建任务失败: ${error instanceof Error ? error.message : String(error)}`)
      return false
    }
  }

  async function retryTask(taskId: string) {
    setupListeners()
    try {
      progressFeed.value = []
      lastProgressAt.value = null
      const task = await retryTaskRecord(taskId)
      currentTask.value = task
      await refreshHistory()
      return launchTask(task)
    } catch (error: unknown) {
      ElMessage.error(`重试任务失败: ${error instanceof Error ? error.message : String(error)}`)
      await refreshHistory()
      return false
    }
  }

  async function loadTask(taskId: string) {
    const task = await getTask(taskId)
    if (task) {
      currentTask.value = task
      if (!progressFeed.value.length) {
        progressFeed.value = seedProgressFeedFromTask(task)
      }
      if (task.status === 'running' || task.status === 'pending') {
        startPolling()
      } else {
        stopPolling()
      }
    }
  }

  async function regenerateFromNode(nodeId: string) {
    setupListeners()
    if (!currentTask.value) return false
    const stages = stagesForNode(nodeId)
    progressFeed.value = []
    lastProgressAt.value = null
    markStagesForRerun(currentTask.value, stages)
    return launchTask(currentTask.value, stages)
  }

  async function stopCurrentTask() {
    if (!currentTask.value) return
    stopPolling()
    currentTask.value.status = 'stopped'
    await stopEngine(currentTask.value.id)
    await loadTask(currentTask.value.id)
    await refreshHistory()
  }

  function cancelTask() {
    stopPolling()
    currentTask.value = null
    progressFeed.value = []
    lastProgressAt.value = null
  }

  async function removeTask(taskId: string) {
    await deleteTask(taskId)
    await refreshHistory()
    if (currentTask.value?.id === taskId) {
      currentTask.value = null
    }
  }

  async function packageCurrentTask() {
    if (!currentTask.value) return
    currentTask.value = await packageTask(currentTask.value.id)
    await refreshHistory()
  }

  async function openResultPath(targetPath: string | null | undefined) {
    if (!targetPath) {
      return false
    }
    return openPath(targetPath)
  }

  function startPolling() {
    stopPolling()
    timer = window.setInterval(async () => {
      if (!currentTask.value) {
        stopPolling()
        return
      }
      const next = await getTask(currentTask.value.id)
      if (next) {
        currentTask.value = next
      }
      await refreshHistory()
      if (!next || (next.status !== 'running' && next.status !== 'pending')) {
        stopPolling()
      }
    }, 1200)
  }

  function stopPolling() {
    if (timer !== null) {
      window.clearInterval(timer)
      timer = null
    }
  }

  return {
    currentTask,
    history,
    progressFeed,
    lastProgressAt,
    isGenerating,
    hydrate,
    refreshHistory,
    startTask,
    retryTask,
    regenerateFromNode,
    loadTask,
    stopCurrentTask,
    cancelTask,
    removeTask,
    packageCurrentTask,
    openResultPath,
    startPolling,
    stopPolling,
    canRetryTaskStatus
  }
})
