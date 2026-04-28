export type SystemType = 'web' | 'mobile' | 'desktop'
export type TaskStatus = 'pending' | 'running' | 'completed' | 'failed'

export interface BasicSettings {
  outputDir: string
  copyrightOwner: string
  address: string
  postalCode: string
  contactPerson: string
  phone: string
  email: string
  mobile: string
  fax: string
  bankName: string
  bankAccount: string
  applicantName: string
}

export interface AISettings {
  baseUrl: string
  apiKey: string
  model: string
  lastTestedAt: string | null
  connectionStatus: 'untested' | 'testing' | 'connected' | 'failed'
  connectionMessage: string
}

export interface TemplateRecord {
  id: string
  name: string
  path: string
  status: 'imported' | 'parsed' | 'failed'
  placeholderCount: number
  updatedAt: string
}

export interface SystemSettings {
  theme: 'light' | 'dark'
  autoOpenOutputDir: boolean
  logLevel: 'info' | 'debug' | 'warn'
}

export interface TaskNode {
  id: string
  name: string
  outputType: 'document' | 'html' | 'image' | 'package'
  outputName: string
  outputId: string
  status: TaskStatus
  progress: number
  error: string | null
}

export interface PhaseRecord {
  id: string
  name: string
  status: TaskStatus
  tasks: TaskNode[]
}

export interface TaskResultStats {
  durationSeconds: number
  tokenUsage: number
  aiCalls: number
  engineMode: string
}

export interface TaskResult {
  previewUrl: string | null
  outputDir: string | null
  archivePath: string | null
  stats: TaskResultStats
}

export interface TaskRecord {
  id: string
  title: string
  systemType: SystemType
  status: TaskStatus
  phases: PhaseRecord[]
  result: TaskResult
  createdAt: string
  updatedAt: string
  completedAt: string | null
}

export interface RuntimeStatus {
  pythonAvailable: boolean
  pythonCommand: string | null
  engineEntry: string
  dataDir: string
  dbPath: string
}

export interface BootstrapPayload {
  basic: BasicSettings
  ai: AISettings
  notes: string
  system: SystemSettings
  templates: TemplateRecord[]
  history: TaskRecord[]
  currentTask: TaskRecord | null
  runtime: RuntimeStatus
}
