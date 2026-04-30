export type SystemType = 'web' | 'mobile' | 'desktop'
export type TaskStatus = 'pending' | 'running' | 'completed' | 'failed' | 'stopped'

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

export type PlaceholderType = 'text' | 'table' | 'image' | 'list' | 'block'
export type PlaceholderSourceField = 'functional' | 'arch' | 'page' | 'custom'

export interface PlaceholderDef {
  raw: string
  key: string
  type: PlaceholderType
  sourceField?: PlaceholderSourceField
  description?: string
  required: boolean
  occurrenceCount: number
}

export interface TemplateIssue {
  level: 'error' | 'warning' | 'info'
  message: string
  placeholder?: string
  suggestion?: string
}

export interface TemplateMeta {
  fileSizeBytes: number
  parsedAt: string
  placeholders: PlaceholderDef[]
  placeholderCount: number
  structure?: TemplateStructure
  validateStatus: 'valid' | 'warning' | 'invalid' | 'unparsed'
  issues: TemplateIssue[]
  author?: string
  docCreatedAt?: string
}

export type TemplateBlockType = 'title' | 'heading' | 'paragraph' | 'table' | 'image' | 'header' | 'footer'
export type TemplateBlockSource = 'auto' | 'softwareInfo' | 'functional' | 'arch' | 'page' | 'image' | 'keep' | 'custom'

export interface TemplateBlockRule {
  source: TemplateBlockSource
  instruction: string
  replaceMode: 'replace' | 'append' | 'keepStyle'
}

export interface TemplateStructureBlock {
  id: string
  order: number
  type: TemplateBlockType
  level: number
  title: string
  sampleText: string
  rule: TemplateBlockRule
}

export interface TemplateStructure {
  schemaVersion: number
  blockCount: number
  title: string
  blocks: TemplateStructureBlock[]
}

export interface TemplateRecord {
  id: string
  name: string
  /** 用户自定义显示名称，默认等于 name */
  displayName: string
  path: string
  /** 备注信息 */
  remark: string
  status: 'imported' | 'parsed' | 'failed'
  placeholderCount: number
  meta?: TemplateMeta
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

export interface TaskArtifact {
  type: string
  label: string
  path: string
  stage: string
  isFinal: boolean
}

export interface TaskResult {
  previewUrl: string | null
  outputDir: string | null
  archivePath: string | null
  stats: TaskResultStats
  artifacts: TaskArtifact[]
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
  pythonDependenciesOk: boolean
  missingPythonModules: string[]
  installCommand: string | null
  requirementsPath: string | null
  engineReady: boolean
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
