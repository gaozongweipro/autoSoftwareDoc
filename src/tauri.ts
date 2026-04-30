import type {
  AISettings,
  BasicSettings,
  BootstrapPayload,
  PlaceholderDef,
  PhaseRecord,
  RuntimeStatus,
  SystemSettings,
  SystemType,
  TaskArtifact,
  TaskRecord,
  TemplateRecord
} from './types'

const STORAGE_KEYS = {
  basic: 'soft-copyright.basic',
  ai: 'soft-copyright.ai',
  notes: 'soft-copyright.notes',
  system: 'soft-copyright.system',
  templates: 'soft-copyright.templates',
  history: 'soft-copyright.history'
} as const

type InvokeFn = <T>(command: string, args?: Record<string, unknown>) => Promise<T>

function isTauriRuntime() {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

async function getInvoke() {
  const mod = await import('@tauri-apps/api/core')
  return mod.invoke as InvokeFn
}

function now() {
  return new Date().toISOString()
}

function readStorage<T>(key: string, fallback: T): T {
  if (typeof localStorage === 'undefined') {
    return fallback
  }
  const raw = localStorage.getItem(key)
  if (!raw) {
    return fallback
  }
  try {
    return JSON.parse(raw) as T
  } catch {
    return fallback
  }
}

function writeStorage<T>(key: string, value: T) {
  if (typeof localStorage === 'undefined') {
    return
  }
  localStorage.setItem(key, JSON.stringify(value))
}

function downloadTextFile(filename: string, content: string) {
  const blob = new Blob([content], { type: 'application/json;charset=utf-8' })
  const url = URL.createObjectURL(blob)
  const anchor = document.createElement('a')
  anchor.href = url
  anchor.download = filename
  anchor.click()
  URL.revokeObjectURL(url)
}

function pickJsonFile(): Promise<File | null> {
  return new Promise((resolve) => {
    const input = document.createElement('input')
    input.type = 'file'
    input.accept = '.json,application/json'
    input.onchange = () => resolve(input.files?.[0] ?? null)
    input.oncancel = () => resolve(null)
    input.click()
  })
}

function defaultBasicSettings(): BasicSettings {
  return {
    outputDir: 'outputs',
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

function defaultAISettings(): AISettings {
  return {
    baseUrl: 'https://api.openai.com/v1',
    apiKey: '',
    model: 'gpt-4.1',
    lastTestedAt: null,
    connectionStatus: 'untested',
    connectionMessage: '尚未测试连接'
  }
}

function defaultSystemSettings(): SystemSettings {
  return {
    theme: 'light',
    autoOpenOutputDir: false,
    logLevel: 'info'
  }
}

function mockTemplatePlaceholders(templateName: string): PlaceholderDef[] {
  const defaults: PlaceholderDef[] = [
    {
      raw: '{{软件名称}}',
      key: '软件名称',
      type: 'text',
      sourceField: 'custom',
      required: true,
      occurrenceCount: 1
    },
    {
      raw: '{{软件版本}}',
      key: '软件版本',
      type: 'text',
      sourceField: 'custom',
      required: true,
      occurrenceCount: 1
    }
  ]

  if (templateName.includes('功能')) {
    defaults.push({
      raw: '{{BLOCK:功能设计内容}}',
      key: 'BLOCK:功能设计内容',
      type: 'block',
      sourceField: 'functional',
      required: true,
      occurrenceCount: 1
    })
  }

  if (templateName.includes('架构')) {
    defaults.push({
      raw: '{{BLOCK:架构设计内容}}',
      key: 'BLOCK:架构设计内容',
      type: 'block',
      sourceField: 'arch',
      required: true,
      occurrenceCount: 1
    })
  }

  if (templateName.includes('页面') || templateName.includes('手册')) {
    defaults.push({
      raw: '{{BLOCK:页面设计内容}}',
      key: 'BLOCK:页面设计内容',
      type: 'block',
      sourceField: 'page',
      required: false,
      occurrenceCount: 1
    })
  }

  return defaults
}

function createMockTemplateRecord(templateName: string): TemplateRecord {
  const placeholders = mockTemplatePlaceholders(templateName)
  const blocks = [
    {
      id: 'block-1',
      order: 1,
      type: 'title' as const,
      level: 1,
      title: templateName.replace(/\.docx$/i, ''),
      sampleText: templateName.replace(/\.docx$/i, ''),
      rule: { source: 'softwareInfo' as const, instruction: '根据软件名称和版本生成文档标题', replaceMode: 'keepStyle' as const }
    },
    {
      id: 'block-2',
      order: 2,
      type: 'heading' as const,
      level: 1,
      title: '功能设计',
      sampleText: '功能设计',
      rule: { source: 'functional' as const, instruction: '根据功能分析结果生成章节正文', replaceMode: 'keepStyle' as const }
    },
    {
      id: 'block-3',
      order: 3,
      type: 'heading' as const,
      level: 1,
      title: '架构设计',
      sampleText: '架构设计',
      rule: { source: 'arch' as const, instruction: '根据架构分析结果生成章节正文', replaceMode: 'keepStyle' as const }
    }
  ]
  return {
    id: crypto.randomUUID(),
    name: templateName,
    displayName: templateName,
    path: `browser-mock/${templateName}`,
    remark: '',
    status: 'parsed',
    placeholderCount: placeholders.length,
    meta: {
      fileSizeBytes: 0,
      parsedAt: now(),
      placeholders,
      placeholderCount: placeholders.length,
      structure: {
        schemaVersion: 1,
        blockCount: blocks.length,
        title: templateName.replace(/\.docx$/i, ''),
        blocks
      },
      validateStatus: placeholders.length ? 'valid' : 'invalid',
      issues: placeholders.length
        ? []
        : [{ level: 'error', message: '未检测到任何占位符', suggestion: '请检查模板格式' }]
    },
    updatedAt: now()
  }
}

function browserRuntime(): RuntimeStatus {
  return {
    pythonAvailable: false,
    pythonCommand: null,
    pythonDependenciesOk: true,
    missingPythonModules: [],
    installCommand: null,
    requirementsPath: null,
    engineReady: true,
    engineEntry: 'browser-mock',
    dataDir: 'localStorage',
    dbPath: 'localStorage'
  }
}

function initialPhases(): PhaseRecord[] {
  return [
    {
      id: 'phase-1',
      name: '阶段一：项目分析',
      status: 'pending',
      tasks: [
        node('1.1', '功能设计', 'document', '项目功能设计文档'),
        node('1.2', '架构设计', 'document', '架构设计及技术选型文档'),
        node('1.3', '页面设计', 'document', '页面流程设计文档')
      ]
    },
    {
      id: 'phase-2',
      name: '阶段二：项目编码',
      status: 'pending',
      tasks: [
        node('2.1', '界面生成', 'html', '演示 HTML 页面'),
        node('2.2', '数据填充', 'document', '模拟演示数据')
      ]
    },
    {
      id: 'phase-3',
      name: '阶段三：图片截取',
      status: 'pending',
      tasks: [
        node('3.1', '架构图', 'image', '系统架构图'),
        node('3.2', '流程图', 'image', '业务流程图'),
        node('3.3', '界面截图', 'image', '演示页面截图')
      ]
    },
    {
      id: 'phase-4',
      name: '阶段四：文档生成',
      status: 'pending',
      tasks: [
        node('4.1', '模板填充', 'document', '正式软著文档'),
        node('4.2', '文档编辑', 'document', '文档编辑清单')
      ]
    }
  ]
}

function node(
  id: string,
  name: string,
  outputType: 'document' | 'html' | 'image' | 'package',
  outputName: string
) {
  return {
    id,
    name,
    outputType,
    outputName,
    outputId: '',
    status: 'pending' as const,
    progress: 0,
    error: null
  }
}

function defaultTaskResult(engineMode: string) {
  return {
    previewUrl: null,
    outputDir: null,
    archivePath: null,
    stats: {
      durationSeconds: 0,
      tokenUsage: 0,
      aiCalls: 0,
      engineMode
    },
    artifacts: [] as TaskArtifact[]
  }
}

function safeFileStem(value: string) {
  const cleaned = value
    .replace(/[<>:"/\\|?*\x00-\x1F]/g, '_')
    .trim()
    .replace(/\s+/g, '_')
    .replace(/^[._\s]+|[._\s]+$/g, '')
  return (cleaned || 'soft-copyright').slice(0, 80)
}

function applyArtifactToNode(task: TaskRecord, phaseId: string, taskIndex: number, artifact: TaskArtifact) {
  const phase = task.phases.find((item) => item.id === phaseId)
  const node = phase?.tasks[taskIndex]
  if (!node) return
  node.outputName = artifact.label
  node.outputId = artifact.path
}

function syncTaskOutputsFromArtifacts(task: TaskRecord) {
  const artifacts = task.result.artifacts ?? []
  if (!artifacts.length) return

  const analysisArtifacts = artifacts.filter((item) => item.stage === 'analysis')
  analysisArtifacts.slice(0, 3).forEach((artifact, index) => applyArtifactToNode(task, 'phase-1', index, artifact))

  const codeArtifacts = artifacts.filter((item) => item.stage === 'code')
  codeArtifacts.slice(0, 2).forEach((artifact, index) => applyArtifactToNode(task, 'phase-2', index, artifact))

  const imageArtifacts = artifacts.filter((item) => item.stage === 'image')
  imageArtifacts.slice(0, 3).forEach((artifact, index) => applyArtifactToNode(task, 'phase-3', index, artifact))

  const fillArtifacts = artifacts.filter((item) => item.stage === 'fill' && item.isFinal)
  const fillNode = task.phases.find((item) => item.id === 'phase-4')?.tasks[0]
  if (fillNode && fillArtifacts.length) {
    fillNode.outputName = fillArtifacts.length === 1
      ? fillArtifacts[0].label
      : `正式软著文档（${fillArtifacts.length}份）`
    fillNode.outputId = fillArtifacts.length === 1
      ? fillArtifacts[0].path
      : (task.result.outputDir ?? fillArtifacts[0].path)
  }

  const editNotesArtifact = artifacts.find((item) => item.stage === 'export' && item.type === 'document')
  if (editNotesArtifact) {
    applyArtifactToNode(task, 'phase-4', 1, editNotesArtifact)
  }
}

function normalizeTaskRecord(task: TaskRecord): TaskRecord {
  const normalized: TaskRecord = {
    ...task,
    phases: task.phases ?? initialPhases(),
    result: {
      previewUrl: task.result?.previewUrl ?? null,
      outputDir: task.result?.outputDir ?? null,
      archivePath: task.result?.archivePath ?? null,
      stats: {
        durationSeconds: task.result?.stats?.durationSeconds ?? 0,
        tokenUsage: task.result?.stats?.tokenUsage ?? 0,
        aiCalls: task.result?.stats?.aiCalls ?? 0,
        engineMode: task.result?.stats?.engineMode ?? 'browser-mock'
      },
      artifacts: Array.isArray(task.result?.artifacts) ? task.result.artifacts : []
    }
  }

  syncTaskOutputsFromArtifacts(normalized)
  return normalized
}

function phaseIdForStage(stage: string) {
  switch (stage) {
    case 'analysis':
      return 'phase-1'
    case 'code':
      return 'phase-2'
    case 'image':
      return 'phase-3'
    case 'fill':
    case 'export':
      return 'phase-4'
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

function applyMockProgress(
  task: TaskRecord,
  event: {
    stage: string
    step: string
    percent: number
    artifactLabel?: string
    artifactPath?: string
  }
) {
  task.status = 'running'
  const phaseId = phaseIdForStage(event.stage)
  if (!phaseId) return

  const phase = task.phases.find((item) => item.id === phaseId)
  if (!phase) return
  if (phase.status !== 'completed') {
    phase.status = 'running'
  }

  const taskIndex = taskIndexForStageStep(event.stage, event.step)
  if (taskIndex === null || !phase.tasks[taskIndex]) return

  phase.tasks.forEach((node, index) => {
    if (index < taskIndex && node.status !== 'completed') {
      node.status = 'completed'
      node.progress = 100
      node.error = null
    }
  })

  const node = phase.tasks[taskIndex]
  node.error = null
  if (event.artifactLabel) {
    node.outputName = event.artifactLabel
  }
  if (event.artifactPath) {
    node.outputId = event.artifactPath
  }
  if (event.step === 'done' || event.percent >= 100) {
    node.status = 'completed'
    node.progress = 100
  } else {
    node.status = 'running'
    node.progress = Math.max(node.progress, event.percent)
  }

  if (phase.tasks.every((item) => item.status === 'completed')) {
    phase.status = 'completed'
  }
}

function readHistory() {
  return readStorage<TaskRecord[]>(STORAGE_KEYS.history, []).map(normalizeTaskRecord)
}

function writeHistory(history: TaskRecord[]) {
  writeStorage(STORAGE_KEYS.history, history)
}

function upsertTask(task: TaskRecord) {
  const history = readHistory()
  const next = [task, ...history.filter((item) => item.id !== task.id)].sort((a, b) =>
    a.updatedAt < b.updatedAt ? 1 : -1
  )
  writeHistory(next)
  return task
}

function simulateBrowserTask(taskId: string) {
  const history = readHistory()
  const task = history.find((item) => item.id === taskId)
  if (!task) {
    return
  }

  let delay = 200
  task.phases.forEach((phase, phaseIndex) => {
    phase.tasks.forEach((taskNode, nodeIndex) => {
      window.setTimeout(() => {
        const snapshot = readHistory().find((item) => item.id === taskId)
        if (!snapshot) {
          return
        }
        snapshot.status = 'running'
        snapshot.updatedAt = now()
        snapshot.phases[phaseIndex].status = 'running'
        snapshot.phases[phaseIndex].tasks[nodeIndex].status = 'running'
        snapshot.phases[phaseIndex].tasks[nodeIndex].progress = 45
        upsertTask({ ...snapshot })
      }, delay)

      delay += 500
      window.setTimeout(() => {
        const snapshot = readHistory().find((item) => item.id === taskId)
        if (!snapshot) {
          return
        }
        snapshot.status = 'running'
        snapshot.updatedAt = now()
        snapshot.phases[phaseIndex].status = 'running'
        snapshot.phases[phaseIndex].tasks[nodeIndex].status = 'completed'
        snapshot.phases[phaseIndex].tasks[nodeIndex].progress = 100
        if (snapshot.phases[phaseIndex].tasks.every((item) => item.status === 'completed')) {
          snapshot.phases[phaseIndex].status = 'completed'
        }
        const allDone = snapshot.phases.every((phaseItem) =>
          phaseItem.tasks.every((item) => item.status === 'completed')
        )
        if (allDone) {
          snapshot.status = 'completed'
          snapshot.completedAt = now()
          snapshot.result = {
            ...defaultTaskResult('browser-mock'),
            previewUrl: '#browser-preview',
            outputDir: 'outputs/browser-mock',
            artifacts: [
              { type: 'analysis_doc', label: '功能分析文档', path: 'outputs/browser-mock/analysis/functional_analysis.md', stage: 'analysis', isFinal: false },
              { type: 'analysis_doc', label: '架构分析文档', path: 'outputs/browser-mock/analysis/arch_analysis.md', stage: 'analysis', isFinal: false },
              { type: 'analysis_doc', label: '页面分析文档', path: 'outputs/browser-mock/analysis/page_analysis.md', stage: 'analysis', isFinal: false },
              { type: 'html', label: '演示 HTML 页面', path: 'outputs/browser-mock/preview/demo.html', stage: 'code', isFinal: false },
              { type: 'document', label: '模拟业务数据', path: 'outputs/browser-mock/preview/mock-data.json', stage: 'code', isFinal: false },
              { type: 'image', label: '系统架构图', path: 'outputs/browser-mock/images/architecture-diagram.svg', stage: 'image', isFinal: false },
              { type: 'image', label: '业务流程图', path: 'outputs/browser-mock/images/flow-diagram.svg', stage: 'image', isFinal: false },
              { type: 'image', label: '演示页面截图', path: 'outputs/browser-mock/images/demo_page_001.png', stage: 'image', isFinal: false },
              { type: 'document', label: '正式软著文档', path: 'outputs/browser-mock/documents/software-final.docx', stage: 'fill', isFinal: true },
              { type: 'document', label: '文档编辑清单', path: 'outputs/browser-mock/documents/document_edit_notes.md', stage: 'export', isFinal: false },
              { type: 'report', label: '生成统计报告', path: 'outputs/browser-mock/documents/generation_report.md', stage: 'export', isFinal: false },
              { type: 'preview', label: '任务预览页', path: 'outputs/browser-mock/preview/index.html', stage: 'export', isFinal: true }
            ]
          }
          syncTaskOutputsFromArtifacts(snapshot)
        }
        upsertTask({ ...snapshot })
      }, delay)

      delay += 400
    })
  })
}

async function invokeOrMock<T>(command: string, args?: Record<string, unknown>) {
  if (isTauriRuntime()) {
    const invoke = await getInvoke()
    return invoke<T>(command, args)
  }
  return mockInvoke<T>(command, args)
}

async function mockInvoke<T>(command: string, args?: Record<string, unknown>) {
  switch (command) {
    case 'bootstrap_app': {
      const history = readHistory()
      const payload: BootstrapPayload = {
        basic: readStorage(STORAGE_KEYS.basic, defaultBasicSettings()),
        ai: readStorage(STORAGE_KEYS.ai, defaultAISettings()),
        notes: readStorage(STORAGE_KEYS.notes, ''),
        system: readStorage(STORAGE_KEYS.system, defaultSystemSettings()),
        templates: readStorage(STORAGE_KEYS.templates, [] as TemplateRecord[]),
        history,
        currentTask: history[0] ? normalizeTaskRecord(history[0]) : null,
        runtime: browserRuntime()
      }
      return payload as T
    }
    case 'save_basic_settings':
      writeStorage(STORAGE_KEYS.basic, args?.settings)
      return args?.settings as T
    case 'pick_output_dir': {
      const current = readStorage(STORAGE_KEYS.basic, defaultBasicSettings()).outputDir
      const selected = window.prompt('请输入本地产出目录（浏览器调试模式）', current)
      if (!selected) {
        return null as T
      }
      return selected as T
    }
    case 'save_ai_settings':
      writeStorage(STORAGE_KEYS.ai, args?.settings)
      return args?.settings as T
    case 'test_ai_settings': {
      const settings = { ...(args?.settings as AISettings) }
      settings.connectionStatus = settings.apiKey ? 'connected' : 'failed'
      settings.connectionMessage = settings.apiKey
        ? '浏览器调试模式下已通过本地校验'
        : '缺少 API Key，未通过本地校验'
      settings.lastTestedAt = now()
      writeStorage(STORAGE_KEYS.ai, settings)
      return settings as T
    }
    case 'save_notes':
      writeStorage(STORAGE_KEYS.notes, args?.notes)
      return args?.notes as T
    case 'save_system_settings':
      writeStorage(STORAGE_KEYS.system, args?.settings)
      return args?.settings as T
    case 'export_settings_bundle': {
      const bundle = {
        app: {
          name: 'soft-copyright-generator',
          schemaVersion: 1,
          exportedAt: now()
        },
        basic: readStorage(STORAGE_KEYS.basic, defaultBasicSettings()),
        ai: readStorage(STORAGE_KEYS.ai, defaultAISettings()),
        notes: readStorage(STORAGE_KEYS.notes, ''),
        system: readStorage(STORAGE_KEYS.system, defaultSystemSettings()),
        templates: readStorage(STORAGE_KEYS.templates, [] as TemplateRecord[])
      }
      const filename = `soft-copyright-settings-${new Date().toISOString().replace(/[:.]/g, '-')}.json`
      downloadTextFile(filename, JSON.stringify(bundle, null, 2))
      return filename as T
    }
    case 'export_templates_config': {
      const templates = readStorage(STORAGE_KEYS.templates, [] as TemplateRecord[])
      const filename = `soft-copyright-templates-${new Date().toISOString().replace(/[:.]/g, '-')}.json`
      downloadTextFile(filename, JSON.stringify(templates, null, 2))
      return filename as T
    }
    case 'import_settings_bundle': {
      const file = await pickJsonFile()
      if (!file) {
        throw new Error('已取消导入')
      }
      const raw = await file.text()
      const bundle = JSON.parse(raw) as Partial<BootstrapPayload> & {
        basic?: BasicSettings
        ai?: AISettings
        notes?: string
        system?: SystemSettings
        templates?: TemplateRecord[]
      }
      writeStorage(STORAGE_KEYS.basic, bundle.basic ?? defaultBasicSettings())
      writeStorage(STORAGE_KEYS.ai, bundle.ai ?? defaultAISettings())
      writeStorage(STORAGE_KEYS.notes, bundle.notes ?? '')
      writeStorage(STORAGE_KEYS.system, bundle.system ?? defaultSystemSettings())
      writeStorage(STORAGE_KEYS.templates, bundle.templates ?? [])
      const history = readHistory()
      const payload: BootstrapPayload = {
        basic: readStorage(STORAGE_KEYS.basic, defaultBasicSettings()),
        ai: readStorage(STORAGE_KEYS.ai, defaultAISettings()),
        notes: readStorage(STORAGE_KEYS.notes, ''),
        system: readStorage(STORAGE_KEYS.system, defaultSystemSettings()),
        templates: readStorage(STORAGE_KEYS.templates, [] as TemplateRecord[]),
        history,
        currentTask: history[0] ? normalizeTaskRecord(history[0]) : null,
        runtime: browserRuntime()
      }
      return payload as T
    }
    case 'import_templates_config': {
      const file = await pickJsonFile()
      if (!file) {
        throw new Error('已取消导入')
      }
      const raw = await file.text()
      const parsed = JSON.parse(raw) as TemplateRecord[] | { templates?: TemplateRecord[] }
      const templates = Array.isArray(parsed) ? parsed : (parsed.templates ?? [])
      writeStorage(STORAGE_KEYS.templates, templates)
      return templates as T
    }
    case 'refresh_runtime_status':
      return browserRuntime() as T
    case 'pick_template_files': {
      const current = readStorage(STORAGE_KEYS.templates, [] as TemplateRecord[])
      const templateName = window.prompt('请输入模板名称（浏览器调试模式）', '采集表模板.docx')
      if (!templateName) {
        return current as T
      }
      const next = [createMockTemplateRecord(templateName), ...current]
        .filter((item, index, list) => list.findIndex((candidate) => candidate.path === item.path) === index)
      writeStorage(STORAGE_KEYS.templates, next)
      return next as T
    }
    case 'reparse_templates': {
      const current = readStorage(STORAGE_KEYS.templates, [] as TemplateRecord[])
      const templateIds = new Set((args?.templateIds as string[] | undefined) ?? current.map((item) => item.id))
      const next = current.map((item) => {
        if (!templateIds.has(item.id)) return item
        const parsed = createMockTemplateRecord(item.name)
        return {
          ...item,
          status: parsed.status,
          placeholderCount: parsed.placeholderCount,
          meta: parsed.meta,
          updatedAt: now()
        }
      })
      writeStorage(STORAGE_KEYS.templates, next)
      return next as T
    }
    case 'save_templates':
      writeStorage(STORAGE_KEYS.templates, args?.templates)
      return args?.templates as T
    case 'create_task': {
      const task: TaskRecord = {
        id: crypto.randomUUID(),
        title: String(args?.title ?? ''),
        systemType: (args?.systemType as SystemType) ?? 'web',
        status: 'pending',
        phases: initialPhases(),
        result: defaultTaskResult('browser-mock'),
        createdAt: now(),
        updatedAt: now(),
        completedAt: null
      }
      upsertTask(task)
      return normalizeTaskRecord(task) as T
    }
    case 'get_task': {
      const task = readHistory().find((item) => item.id === args?.taskId) ?? null
      return task as T
    }
    case 'list_history':
      return readHistory() as T
    case 'delete_task': {
      const history = readHistory()
      const next = history.filter((item) => item.id !== args?.taskId)
      writeHistory(next)
      return true as T
    }
    case 'retry_task': {
      const history = readHistory()
      const task = history.find((item) => item.id === args?.taskId)
      if (!task) {
        throw new Error('Task not found')
      }
      task.status = 'pending'
      task.phases = initialPhases()
      task.result = defaultTaskResult('browser-mock')
      task.updatedAt = now()
      task.completedAt = null
      upsertTask({ ...task })
      return normalizeTaskRecord(task) as T
    }
    case 'package_task': {
      const history = readHistory()
      const task = history.find((item) => item.id === args?.taskId)
      if (!task) {
        throw new Error('Task not found')
      }
      task.updatedAt = now()
      const manifestPath = `outputs/browser-mock/交付清单.md`
      if (!task.result.artifacts.some((item) => item.path === manifestPath)) {
        task.result.artifacts.push({
          type: 'document',
          label: '交付清单',
          path: manifestPath,
          stage: 'package',
          isFinal: true
        })
      }
      const timestamp = now().replace(/[-:]/g, '').replace(/\..+$/, '').replace('T', '_')
      task.result.archivePath = `outputs/browser-mock/archives/${safeFileStem(task.title)}_交付包_${timestamp}.zip`
      upsertTask({ ...task })
      return normalizeTaskRecord(task) as T
    }
    case 'open_path': {
      const targetPath = String(args?.targetPath ?? '')
      if (targetPath) {
        window.alert(`浏览器调试模式下无法直接打开路径，请手动处理：\n${targetPath}`)
      }
      return true as T
    }
    case 'read_text_file': {
      const targetPath = String(args?.targetPath ?? '')
      return `浏览器调试模式无法读取本地文件。\n\n目标路径：${targetPath}` as T
    }
    case 'write_text_file': {
      return true as T
    }
    default:
      throw new Error(`Unsupported mock command: ${command}`)
  }
}

export async function bootstrapApp() {
  return invokeOrMock<BootstrapPayload>('bootstrap_app')
}

export async function saveBasicSettings(settings: BasicSettings) {
  return invokeOrMock<BasicSettings>('save_basic_settings', { settings })
}

export async function pickOutputDir() {
  return invokeOrMock<string | null>('pick_output_dir')
}

export async function saveAISettings(settings: AISettings) {
  return invokeOrMock<AISettings>('save_ai_settings', { settings })
}

export async function testAISettings(settings: AISettings) {
  return invokeOrMock<AISettings>('test_ai_settings', { settings })
}

export async function saveNotes(notes: string) {
  return invokeOrMock<string>('save_notes', { notes })
}

export async function saveSystemSettings(settings: SystemSettings) {
  return invokeOrMock<SystemSettings>('save_system_settings', { settings })
}

export async function exportSettingsBundle() {
  return invokeOrMock<string>('export_settings_bundle')
}

export async function importSettingsBundle() {
  return invokeOrMock<BootstrapPayload>('import_settings_bundle')
}

export async function exportTemplatesConfig() {
  return invokeOrMock<string>('export_templates_config')
}

export async function importTemplatesConfig() {
  return invokeOrMock<TemplateRecord[]>('import_templates_config')
}

export async function refreshRuntimeStatus() {
  return invokeOrMock<RuntimeStatus>('refresh_runtime_status')
}

export async function pickTemplateFiles() {
  return invokeOrMock<TemplateRecord[]>('pick_template_files')
}

export async function saveTemplates(templates: TemplateRecord[]) {
  return invokeOrMock<TemplateRecord[]>('save_templates', { templates })
}

export async function reparseTemplates(templateIds?: string[]) {
  return invokeOrMock<TemplateRecord[]>('reparse_templates', { templateIds })
}

export async function createTask(title: string, systemType: SystemType) {
  return invokeOrMock<TaskRecord>('create_task', { title, systemType })
}

export async function getTask(taskId: string) {
  return invokeOrMock<TaskRecord | null>('get_task', { taskId })
}

export async function listHistory() {
  return invokeOrMock<TaskRecord[]>('list_history')
}

export async function deleteTask(taskId: string) {
  return invokeOrMock<boolean>('delete_task', { taskId })
}

export async function retryTask(taskId: string) {
  return invokeOrMock<TaskRecord>('retry_task', { taskId })
}

export async function packageTask(taskId: string) {
  return invokeOrMock<TaskRecord>('package_task', { taskId })
}

export async function openPath(targetPath: string) {
  return invokeOrMock<boolean>('open_path', { targetPath })
}

export async function readTextFile(targetPath: string) {
  return invokeOrMock<string>('read_text_file', { targetPath })
}

export async function writeTextFile(targetPath: string, content: string) {
  return invokeOrMock<boolean>('write_text_file', { targetPath, content })
}

export async function stopEngine(taskId: string) {
  if (isTauriRuntime()) {
    const invoke = await getInvoke()
    return invoke<boolean>('stop_engine', { taskId })
  }
  return true
}

// ──────────────────────────────────────────────
// 二期：run_engine 及事件监听
// ──────────────────────────────────────────────

/** engine 进度事件 */
export interface EngineProgressEvent {
  taskId: string
  stage: string
  step: string
  percent: number
  message: string
  content?: string
  artifactLabel?: string
  artifactPath?: string
}

/** engine 最终结果事件 */
export interface EngineResultEvent {
  taskId: string
  success: boolean
  payload: Record<string, unknown>
}

/** 模板路径描述（传给 run_engine） */
export interface EngineTplArg {
  template_id: string
  template_path: string
  output_filename: string
}

/**
 * 启动 engine 执行主链路
 * Tauri 模式：通过 invoke 异步启动，进度/结果通过事件推送
 * 浏览器模式：模拟进度序列
 */
export async function runEngine(params: {
  taskId: string
  title: string
  version: string
  brief: string
  applicant: string
  developer: string
  templatePaths: EngineTplArg[]
  stages?: string[]
  dryRun?: boolean
}) {
  if (isTauriRuntime()) {
    const invoke = await getInvoke()
    return invoke<string>('run_engine', {
      taskId: params.taskId,
      title: params.title,
      version: params.version,
      brief: params.brief,
      applicant: params.applicant,
      developer: params.developer,
      templatePaths: params.templatePaths,
      stages: params.stages ?? ['analysis', 'code', 'image', 'fill', 'export'],
      dryRun: params.dryRun ?? false,
    })
  }
  // 浏览器调试模式：模拟进度推送
  simulateBrowserEngine(params.taskId, params.stages)
  return 'browser-mock-output'
}

/** 浏览器模式下模拟 engine 进度事件 */
function simulateBrowserEngine(taskId: string, stages?: string[]) {
  const enabledStages = new Set(stages ?? ['analysis', 'code', 'image', 'fill', 'export'])
  const allSteps: Array<{
    stage: string
    step: string
    percent: number
    message: string
    content?: string
    artifactLabel?: string
    artifactPath?: string
  }> = [
    { stage: 'analysis', step: 'functional', percent: 20, message: '正在生成功能设计分析...' },
    {
      stage: 'analysis',
      step: 'functional',
      percent: 28,
      message: 'functional 分析文档 已生成',
      content: '# 功能设计分析\n\n已完成核心业务模块、用户角色、功能边界与异常流程梳理。',
      artifactLabel: 'functional 分析文档',
      artifactPath: 'outputs/browser-mock/analysis/functional_analysis.md'
    },
    { stage: 'analysis', step: 'arch', percent: 40, message: '正在生成架构设计分析...' },
    {
      stage: 'analysis',
      step: 'arch',
      percent: 48,
      message: 'arch 分析文档 已生成',
      content: '# 架构设计分析\n\n已完成前端、服务端、数据层、第三方接口与部署结构梳理。',
      artifactLabel: 'arch 分析文档',
      artifactPath: 'outputs/browser-mock/analysis/arch_analysis.md'
    },
    { stage: 'analysis', step: 'page', percent: 60, message: '正在生成页面设计分析...' },
    {
      stage: 'analysis',
      step: 'page',
      percent: 68,
      message: 'page 分析文档 已生成',
      content: '# 页面设计分析\n\n已完成页面清单、页面字段、交互路径与主要业务状态设计。',
      artifactLabel: 'page 分析文档',
      artifactPath: 'outputs/browser-mock/analysis/page_analysis.md'
    },
    { stage: 'code', step: 'ui', percent: 68, message: '正在生成可演示 HTML 页面...' },
    {
      stage: 'code',
      step: 'ui',
      percent: 72,
      message: '演示页面已生成',
      content: '<main class="page">演示页面结构已生成，包含看板、列表和详情区域。</main>',
      artifactLabel: '演示页面',
      artifactPath: 'outputs/browser-mock/preview/demo.html'
    },
    { stage: 'code', step: 'data', percent: 74, message: '正在生成模拟业务数据...' },
    {
      stage: 'code',
      step: 'data',
      percent: 76,
      message: '模拟数据已生成',
      content: '{\n  "records": [\n    { "id": "R001", "name": "用户管理", "status": "ready" }\n  ]\n}',
      artifactLabel: '模拟数据',
      artifactPath: 'outputs/browser-mock/preview/mock-data.json'
    },
    { stage: 'image', step: 'arch', percent: 78, message: '正在生成架构图...' },
    { stage: 'image', step: 'arch', percent: 82, message: '架构图已生成', artifactLabel: '架构图', artifactPath: 'outputs/browser-mock/images/architecture-diagram.svg' },
    { stage: 'image', step: 'flow', percent: 84, message: '正在生成流程图...' },
    { stage: 'image', step: 'flow', percent: 87, message: '流程图已生成', artifactLabel: '流程图', artifactPath: 'outputs/browser-mock/images/flow-diagram.svg' },
    { stage: 'image', step: 'screens', percent: 90, message: '正在捕获演示页面截图...' },
    { stage: 'image', step: 'screens', percent: 92, message: '演示页面截图已生成', artifactLabel: '演示页面截图', artifactPath: 'outputs/browser-mock/images/demo_page_001.png' },
    { stage: 'fill', step: 'template_0', percent: 94, message: '正在填充模板...' },
    { stage: 'fill', step: 'template_0', percent: 96, message: '正式软著文档已生成', artifactLabel: '正式软著文档', artifactPath: 'outputs/browser-mock/documents/software-final.docx' },
    { stage: 'export', step: 'finalize', percent: 97, message: '正在导出文档...' },
    { stage: 'export', step: 'finalize', percent: 98, message: '生成统计报告已写入：outputs/browser-mock/documents/generation_report.md' },
    { stage: 'export', step: 'done', percent: 100, message: '全部完成 ✓' },
  ]
  const steps = allSteps.filter(({ stage }) => enabledStages.has(stage))

  let delay = 800
  steps.forEach((event) => {
    window.setTimeout(() => {
      const snapshot = readHistory().find((item) => item.id === taskId)
      if (snapshot) {
        snapshot.updatedAt = now()
        applyMockProgress(snapshot, event)
        upsertTask(normalizeTaskRecord({ ...snapshot }))
      }
      window.dispatchEvent(
        new CustomEvent('engine:progress', {
          detail: { taskId, ...event },
        })
      )
    }, delay)
    delay += 900
  })

  // 最终结果
  window.setTimeout(() => {
    const artifacts: TaskArtifact[] = [
      { type: 'analysis_doc', label: '功能分析文档', path: 'outputs/browser-mock/analysis/functional_analysis.md', stage: 'analysis', isFinal: false },
      { type: 'analysis_doc', label: '架构分析文档', path: 'outputs/browser-mock/analysis/arch_analysis.md', stage: 'analysis', isFinal: false },
      { type: 'analysis_doc', label: '页面分析文档', path: 'outputs/browser-mock/analysis/page_analysis.md', stage: 'analysis', isFinal: false },
      { type: 'html', label: '演示 HTML 页面', path: 'outputs/browser-mock/preview/demo.html', stage: 'code', isFinal: false },
      { type: 'document', label: '模拟业务数据', path: 'outputs/browser-mock/preview/mock-data.json', stage: 'code', isFinal: false },
      { type: 'image', label: '系统架构图', path: 'outputs/browser-mock/images/architecture-diagram.svg', stage: 'image', isFinal: false },
      { type: 'image', label: '业务流程图', path: 'outputs/browser-mock/images/flow-diagram.svg', stage: 'image', isFinal: false },
      { type: 'image', label: '演示页面截图', path: 'outputs/browser-mock/images/demo_page_001.png', stage: 'image', isFinal: false },
      { type: 'document', label: '正式软著文档', path: 'outputs/browser-mock/documents/software-final.docx', stage: 'fill', isFinal: true },
      { type: 'document', label: '文档编辑清单', path: 'outputs/browser-mock/documents/document_edit_notes.md', stage: 'export', isFinal: false },
      { type: 'report', label: '生成统计报告', path: 'outputs/browser-mock/documents/generation_report.md', stage: 'export', isFinal: false },
      { type: 'preview', label: '任务预览页', path: 'outputs/browser-mock/preview/index.html', stage: 'export', isFinal: true },
    ]

    const snapshot = readHistory().find((item) => item.id === taskId)
    if (snapshot) {
      snapshot.status = 'completed'
      snapshot.updatedAt = now()
      snapshot.completedAt = now()
      snapshot.result = {
        ...defaultTaskResult('browser-mock'),
        previewUrl: 'outputs/browser-mock/preview/index.html',
        outputDir: 'outputs/browser-mock',
        stats: {
          durationSeconds: 8,
          tokenUsage: 0,
          aiCalls: artifacts.length,
          engineMode: 'browser-mock'
        },
        artifacts
      }
      snapshot.phases.forEach((phase) => {
        phase.status = 'completed'
        phase.tasks.forEach((node) => {
          node.status = 'completed'
          node.progress = 100
          node.error = null
        })
      })
      upsertTask(normalizeTaskRecord({ ...snapshot }))
    }

    window.dispatchEvent(
      new CustomEvent('engine:result', {
        detail: {
          taskId,
          success: true,
          payload: {
            status: 'success',
            task_id: taskId,
            duration_seconds: 8,
            artifacts,
            preview_url: 'outputs/browser-mock/preview/index.html',
          },
        },
      })
    )
  }, delay + 400)
}

/**
 * 监听 engine 进度事件（自动适配 Tauri / 浏览器）
 * 返回取消监听函数
 */
export async function onEngineProgress(
  cb: (event: EngineProgressEvent) => void
): Promise<() => void> {
  if (isTauriRuntime()) {
    const { listen } = await import('@tauri-apps/api/event')
    const unlisten = await listen<EngineProgressEvent>('engine:progress', (e) => cb(e.payload))
    return unlisten
  }
  // 浏览器模式监听 CustomEvent
  const handler = (e: Event) => cb((e as CustomEvent).detail)
  window.addEventListener('engine:progress', handler)
  return () => window.removeEventListener('engine:progress', handler)
}

/**
 * 监听 engine 最终结果事件（自动适配 Tauri / 浏览器）
 * 返回取消监听函数
 */
export async function onEngineResult(
  cb: (event: EngineResultEvent) => void
): Promise<() => void> {
  if (isTauriRuntime()) {
    const { listen } = await import('@tauri-apps/api/event')
    const unlisten = await listen<EngineResultEvent>('engine:result', (e) => cb(e.payload))
    return unlisten
  }
  const handler = (e: Event) => cb((e as CustomEvent).detail)
  window.addEventListener('engine:result', handler)
  return () => window.removeEventListener('engine:result', handler)
}

/**
 * 监听 engine 错误事件（自动适配 Tauri / 浏览器）
 */
export async function onEngineError(
  cb: (event: EngineResultEvent) => void
): Promise<() => void> {
  if (isTauriRuntime()) {
    const { listen } = await import('@tauri-apps/api/event')
    const unlisten = await listen<EngineResultEvent>('engine:error', (e) => cb(e.payload))
    return unlisten
  }
  const handler = (e: Event) => cb((e as CustomEvent).detail)
  window.addEventListener('engine:error', handler)
  return () => window.removeEventListener('engine:error', handler)
}
