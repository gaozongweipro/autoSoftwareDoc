import type {
  AISettings,
  BasicSettings,
  BootstrapPayload,
  PhaseRecord,
  RuntimeStatus,
  SystemSettings,
  SystemType,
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

function browserRuntime(): RuntimeStatus {
  return {
    pythonAvailable: false,
    pythonCommand: null,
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
        node('2.1', '界面生成', 'html', '可演示 HTML 界面'),
        node('2.2', '数据填充', 'document', '模拟演示数据')
      ]
    },
    {
      id: 'phase-3',
      name: '阶段三：图片截取',
      status: 'pending',
      tasks: [
        node('3.1', '架构图', 'image', '架构图占位图'),
        node('3.2', '流程图', 'image', '流程图占位图'),
        node('3.3', '界面截图', 'image', '页面截图占位图')
      ]
    },
    {
      id: 'phase-4',
      name: '阶段四：文档生成',
      status: 'pending',
      tasks: [
        node('4.1', '模板填充', 'document', '一期模拟文档'),
        node('4.2', '文档编辑', 'document', '可编辑文档占位')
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
    outputId: id,
    status: 'pending' as const,
    progress: 0,
    error: null
  }
}

function readHistory() {
  return readStorage<TaskRecord[]>(STORAGE_KEYS.history, [])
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
            previewUrl: '#browser-preview',
            outputDir: 'outputs/browser-mock',
            archivePath: null,
            stats: {
              durationSeconds: 8,
              tokenUsage: 0,
              aiCalls: 0,
              engineMode: 'browser-mock'
            }
          }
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
        currentTask: history[0] ?? null,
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
    case 'pick_template_files': {
      const current = readStorage(STORAGE_KEYS.templates, [] as TemplateRecord[])
      const templateName = window.prompt('请输入模板名称（浏览器调试模式）', '采集表模板.docx')
      if (!templateName) {
        return current as T
      }
      const next = [
        {
          id: crypto.randomUUID(),
          name: templateName,
          path: `browser-mock/${templateName}`,
          status: 'imported',
          placeholderCount: 0,
          updatedAt: now()
        },
        ...current
      ]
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
        result: {
          previewUrl: null,
          outputDir: null,
          archivePath: null,
          stats: {
            durationSeconds: 0,
            tokenUsage: 0,
            aiCalls: 0,
            engineMode: 'browser-mock'
          }
        },
        createdAt: now(),
        updatedAt: now(),
        completedAt: null
      }
      upsertTask(task)
      simulateBrowserTask(task.id)
      return task as T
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
    case 'package_task': {
      const history = readHistory()
      const task = history.find((item) => item.id === args?.taskId)
      if (!task) {
        throw new Error('Task not found')
      }
      task.updatedAt = now()
      task.result.archivePath = `outputs/browser-mock/${task.id}.zip`
      upsertTask({ ...task })
      return task as T
    }
    case 'open_path': {
      const targetPath = String(args?.targetPath ?? '')
      if (targetPath) {
        window.alert(`浏览器调试模式下无法直接打开路径，请手动处理：\n${targetPath}`)
      }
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

export async function pickTemplateFiles() {
  return invokeOrMock<TemplateRecord[]>('pick_template_files')
}

export async function saveTemplates(templates: TemplateRecord[]) {
  return invokeOrMock<TemplateRecord[]>('save_templates', { templates })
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

export async function packageTask(taskId: string) {
  return invokeOrMock<TaskRecord>('package_task', { taskId })
}

export async function openPath(targetPath: string) {
  return invokeOrMock<boolean>('open_path', { targetPath })
}
