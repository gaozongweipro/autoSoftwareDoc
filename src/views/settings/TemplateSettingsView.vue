<script setup lang="ts">
import { computed, ref } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import { Delete, Download, Document, Edit, Refresh, Upload, UploadFilled, View } from '@element-plus/icons-vue'

import { useSettingsStore } from '@/stores/settings'
import type { TemplateBlockSource, TemplateMeta, TemplateRecord, TemplateStructureBlock } from '@/types'

const settingsStore = useSettingsStore()

const filterStatus = ref<'' | 'imported' | 'parsed' | 'failed'>('')
const detailVisible = ref(false)
const selectedTemplate = ref<TemplateRecord | null>(null)

const sourceOptions: Array<{ label: string; value: TemplateBlockSource }> = [
  { label: '自动判断', value: 'auto' },
  { label: '软件基础信息', value: 'softwareInfo' },
  { label: '功能分析', value: 'functional' },
  { label: '架构/技术分析', value: 'arch' },
  { label: '页面/流程分析', value: 'page' },
  { label: '图片素材', value: 'image' },
  { label: '保留原文', value: 'keep' },
  { label: '自定义要求', value: 'custom' }
]

const replaceModeOptions = [
  { label: '替换内容', value: 'replace' },
  { label: '追加内容', value: 'append' },
  { label: '保留样式替换', value: 'keepStyle' }
]

const parsedCount = computed(() => settingsStore.templates.filter((item) => item.status === 'parsed').length)
const totalBlockCount = computed(() =>
  settingsStore.templates.reduce((sum, item) => sum + (item.meta?.structure?.blockCount ?? 0), 0)
)

function normalize(template: TemplateRecord): TemplateRecord {
  return {
    ...template,
    displayName: template.displayName ?? template.name,
    remark: template.remark ?? '',
    placeholderCount: template.meta?.placeholderCount ?? template.placeholderCount ?? 0
  }
}

const filteredTemplates = computed(() => {
  const list = settingsStore.templates.map(normalize)
  if (!filterStatus.value) return list
  return list.filter((item) => item.status === filterStatus.value)
})

function statusText(status: TemplateRecord['status']) {
  return status === 'parsed' ? '结构已解析' : status === 'failed' ? '解析失败' : '未解析'
}

function validationTag(meta?: TemplateMeta) {
  switch (meta?.validateStatus) {
    case 'valid':
      return { label: '可用', type: 'success' as const }
    case 'warning':
      return { label: '有提醒', type: 'warning' as const }
    case 'invalid':
      return { label: '异常', type: 'danger' as const }
    default:
      return { label: '未解析', type: 'info' as const }
  }
}

function blockTypeText(type: TemplateStructureBlock['type']) {
  const map: Record<TemplateStructureBlock['type'], string> = {
    title: '文档标题',
    heading: '章节标题',
    paragraph: '正文',
    table: '表格',
    image: '图片',
    header: '页眉',
    footer: '页脚'
  }
  return map[type] ?? type
}

function formatSize(bytes: number) {
  if (!bytes) return '-'
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`
}

function structurePreview(template: TemplateRecord) {
  const blocks = template.meta?.structure?.blocks ?? []
  if (!blocks.length) return '未解析到结构'
  return blocks
    .filter((item) => item.type !== 'paragraph' || item.order <= 12)
    .slice(0, 12)
    .map((item) => {
      const prefix = item.type === 'heading' || item.type === 'title' ? '#'.repeat(Math.max(1, item.level || 1)) : '-'
      return `${prefix} ${blockTypeText(item.type)}：${item.title || item.sampleText || '未命名区块'}`
    })
    .join('\n')
}

function editableBlocks(template: TemplateRecord) {
  return template.meta?.structure?.blocks ?? []
}

async function handleImportFiles() {
  await settingsStore.importTemplates()
  ElMessage.success('模板文件已导入并解析为结构模板')
}

async function handleExportConfig() {
  const target = await settingsStore.exportTemplateConfig()
  ElMessage.success(`模板结构配置已导出：${target}`)
}

async function handleImportConfig() {
  await settingsStore.importTemplateConfig()
  selectedTemplate.value = null
  detailVisible.value = false
  ElMessage.success('模板结构配置已导入')
}

async function handleReparse(templateIds?: string[]) {
  await settingsStore.reparseTemplateMeta(templateIds)
  if (selectedTemplate.value && (!templateIds || templateIds.includes(selectedTemplate.value.id))) {
    selectedTemplate.value =
      settingsStore.templates.find((item) => item.id === selectedTemplate.value?.id) ?? null
  }
  ElMessage.success('模板结构已重新解析')
}

async function handleRemove(templateId: string, name: string) {
  try {
    await ElMessageBox.confirm(`确定删除模板「${name}」吗？`, '删除确认', {
      confirmButtonText: '确定删除',
      cancelButtonText: '取消',
      type: 'warning'
    })
    await settingsStore.removeTemplate(templateId)
    if (selectedTemplate.value?.id === templateId) {
      selectedTemplate.value = null
      detailVisible.value = false
    }
    ElMessage.success('模板已删除')
  } catch {
    // canceled
  }
}

async function persistTemplate(template: TemplateRecord, successMessage = '模板配置已保存') {
  await settingsStore.updateTemplate(template)
  selectedTemplate.value = normalize(template)
  ElMessage.success(successMessage)
}

function openDetail(template: TemplateRecord) {
  selectedTemplate.value = normalize(template)
  detailVisible.value = true
}
</script>

<template>
  <section class="template-page">
    <div class="template-topbar">
      <div>
        <h2>模板设置</h2>
        <p>上传可用 DOCX 文件，系统解析标题、正文、表格、图片等结构，用作后续动态生成模板。</p>
      </div>
      <div class="template-actions">
        <el-button :icon="Download" :disabled="!settingsStore.templates.length" @click="handleExportConfig">
          导出结构配置
        </el-button>
        <el-button :icon="Upload" @click="handleImportConfig">导入结构配置</el-button>
        <el-button :icon="Refresh" :disabled="!settingsStore.templates.length" @click="handleReparse()">
          全部重新解析
        </el-button>
      </div>
    </div>

    <button class="upload-zone" type="button" @click="handleImportFiles">
      <el-icon><UploadFilled /></el-icon>
      <span>点击选择模板文件上传</span>
      <small>支持 .docx，可一次选择多个文件；模板无需预置占位符</small>
    </button>

    <div class="summary-strip">
      <span>模板文件：{{ settingsStore.templates.length }}</span>
      <span>解析成功：{{ parsedCount }}</span>
      <span>结构区块：{{ totalBlockCount }}</span>
      <el-select v-model="filterStatus" placeholder="全部状态" clearable size="small">
        <el-option label="全部" value="" />
        <el-option label="未解析" value="imported" />
        <el-option label="结构已解析" value="parsed" />
        <el-option label="解析失败" value="failed" />
      </el-select>
    </div>

    <el-empty v-if="!filteredTemplates.length" description="暂无模板文件" />

    <div v-else class="template-list">
      <article v-for="template in filteredTemplates" :key="template.id" class="template-item">
        <div class="file-row">
          <el-icon><Document /></el-icon>
          <div class="file-main">
            <el-input
              v-model="template.displayName"
              size="small"
              placeholder="模板显示名称"
              @change="persistTemplate(template)"
            />
            <span>{{ template.name }} · {{ formatSize(template.meta?.fileSizeBytes ?? 0) }}</span>
          </div>
          <el-button size="small" @click="handleReparse([template.id])">重新解析</el-button>
        </div>

        <div class="parse-line">
          <span>解析状态</span>
          <el-tag :type="template.status === 'parsed' ? 'success' : template.status === 'failed' ? 'danger' : 'info'">
            {{ statusText(template.status) }}
          </el-tag>
          <span class="muted">解析时间：{{ template.meta?.parsedAt ?? '-' }}</span>
          <span class="muted">结构区块：{{ template.meta?.structure?.blockCount ?? 0 }} 项</span>
          <el-tag :type="validationTag(template.meta).type" size="small">{{ validationTag(template.meta).label }}</el-tag>
        </div>

        <div class="editor-row">
          <el-input :model-value="structurePreview(template)" type="textarea" :rows="8" readonly resize="none" />
          <div class="editor-actions">
            <el-button :icon="Edit" type="primary" @click="openDetail(template)">编辑结构</el-button>
            <el-button :icon="View" @click="openDetail(template)">查看</el-button>
            <el-button :icon="Delete" type="danger" plain @click="handleRemove(template.id, template.displayName)">
              删除
            </el-button>
          </div>
        </div>

        <label class="remark-box">
          <span>全局生成要求</span>
          <el-input
            v-model="template.remark"
            type="textarea"
            maxlength="300"
            show-word-limit
            :rows="3"
            placeholder="例如：保持原文档排版和表格结构，正文使用软著申报语气，图片位置按原模板保留并替换为对应系统截图。"
            @change="persistTemplate(template, '全局要求已保存')"
          />
        </label>
      </article>
    </div>

    <el-drawer v-model="detailVisible" title="模板结构编辑" size="58%">
      <el-empty v-if="!selectedTemplate" description="未选择模板" />
      <template v-else>
        <el-descriptions :column="1" border>
          <el-descriptions-item label="模板名称">{{ selectedTemplate.displayName }}</el-descriptions-item>
          <el-descriptions-item label="文件路径">{{ selectedTemplate.path }}</el-descriptions-item>
          <el-descriptions-item label="识别标题">{{ selectedTemplate.meta?.structure?.title ?? '-' }}</el-descriptions-item>
          <el-descriptions-item label="结构区块">{{ selectedTemplate.meta?.structure?.blockCount ?? 0 }}</el-descriptions-item>
        </el-descriptions>

        <div class="block-list">
          <article v-for="block in editableBlocks(selectedTemplate)" :key="block.id" class="block-editor">
            <div class="block-head">
              <el-tag size="small">{{ block.order }}</el-tag>
              <el-tag size="small" effect="plain">{{ blockTypeText(block.type) }}</el-tag>
              <el-input
                v-model="block.title"
                size="small"
                placeholder="区块标题/识别名称"
                @change="persistTemplate(selectedTemplate!, '结构标题已保存')"
              />
            </div>

            <p class="sample-text">{{ block.sampleText || '无文本样例，可能是图片、空段落或纯格式区块。' }}</p>

            <div class="rule-grid">
              <el-select v-model="block.rule.source" size="small" @change="persistTemplate(selectedTemplate!, '内容来源已保存')">
                <el-option
                  v-for="option in sourceOptions"
                  :key="option.value"
                  :label="option.label"
                  :value="option.value"
                />
              </el-select>
              <el-select v-model="block.rule.replaceMode" size="small" @change="persistTemplate(selectedTemplate!, '替换方式已保存')">
                <el-option
                  v-for="option in replaceModeOptions"
                  :key="option.value"
                  :label="option.label"
                  :value="option.value"
                />
              </el-select>
            </div>

            <el-input
              v-model="block.rule.instruction"
              type="textarea"
              :rows="2"
              placeholder="写给 Agent 的生成/替换要求"
              @change="persistTemplate(selectedTemplate!, '生成要求已保存')"
            />
          </article>
        </div>

        <div class="issue-list">
          <h3>解析提醒</h3>
          <el-empty v-if="!selectedTemplate.meta?.issues?.length" description="未发现问题" />
          <div v-for="(issue, index) in selectedTemplate.meta?.issues" v-else :key="index" class="issue-item">
            <el-tag :type="issue.level === 'error' ? 'danger' : issue.level === 'warning' ? 'warning' : 'info'">
              {{ issue.level }}
            </el-tag>
            <span>{{ issue.message }}</span>
          </div>
        </div>
      </template>
    </el-drawer>
  </section>
</template>

<style scoped>
.template-page {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.template-topbar,
.template-actions,
.summary-strip,
.file-row,
.parse-line,
.editor-row,
.editor-actions,
.issue-item,
.block-head,
.rule-grid {
  display: flex;
  align-items: center;
}

.template-topbar {
  justify-content: space-between;
  gap: 16px;
}

.template-topbar h2 {
  margin: 0 0 6px;
  font-size: 20px;
}

.template-topbar p,
.file-main span,
.muted,
.sample-text {
  margin: 0;
  color: var(--el-text-color-secondary);
  font-size: 12px;
}

.template-actions,
.parse-line,
.editor-actions,
.summary-strip,
.block-head,
.rule-grid {
  gap: 10px;
}

.upload-zone {
  width: 100%;
  min-height: 132px;
  border: 1px dashed var(--el-border-color);
  border-radius: 8px;
  background: var(--el-fill-color-blank);
  color: var(--el-text-color-primary);
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  cursor: pointer;
}

.upload-zone .el-icon {
  color: var(--el-color-primary);
  font-size: 28px;
}

.upload-zone small {
  color: var(--el-text-color-secondary);
}

.summary-strip .el-select {
  width: 132px;
  margin-left: auto;
}

.template-list {
  display: grid;
  gap: 14px;
}

.template-item,
.block-editor {
  border: 1px solid var(--el-border-color-light);
  border-radius: 8px;
  padding: 14px;
  background: var(--el-bg-color);
}

.file-row {
  gap: 10px;
}

.file-main {
  min-width: 0;
  flex: 1;
  display: grid;
  gap: 6px;
}

.parse-line {
  margin-top: 12px;
  flex-wrap: wrap;
}

.editor-row {
  align-items: stretch;
  gap: 12px;
  margin-top: 12px;
}

.editor-row .el-textarea {
  flex: 1;
}

.editor-actions {
  width: 126px;
  align-items: stretch;
  flex-direction: column;
}

.remark-box,
.block-list,
.block-editor {
  display: grid;
  gap: 10px;
}

.remark-box {
  margin-top: 12px;
}

.remark-box span {
  font-size: 13px;
  color: var(--el-text-color-regular);
}

.block-list,
.issue-list {
  margin-top: 16px;
}

.block-head .el-input {
  flex: 1;
}

.rule-grid .el-select {
  width: 180px;
}

.issue-list h3 {
  margin: 0 0 10px;
  font-size: 15px;
}

.issue-item {
  gap: 10px;
  margin-bottom: 8px;
}

@media (max-width: 860px) {
  .template-topbar,
  .editor-row {
    flex-direction: column;
    align-items: stretch;
  }

  .editor-actions {
    width: auto;
    flex-direction: row;
  }
}
</style>
