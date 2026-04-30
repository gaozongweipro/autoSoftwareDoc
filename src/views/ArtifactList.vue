<script setup lang="ts">
import { computed } from 'vue'
import { ElMessage } from 'element-plus'
import type { TaskArtifact, TaskNode, TaskRecord } from '@/types'
import { useTaskStore } from '@/stores/tasks'

const typeConfig = {
  analysis_doc: { label: '分析文档', icon: '📄', tag: 'primary' },
  document: { label: '文档产物', icon: '📘', tag: 'primary' },
  html: { label: 'HTML 产物', icon: '🌐', tag: 'success' },
  image: { label: '图示产物', icon: '🖼️', tag: 'warning' },
  preview: { label: '任务预览', icon: '🧭', tag: 'success' },
  report: { label: '统计报表', icon: '📊', tag: 'success' },
  package: { label: '压缩包', icon: '📦', tag: 'info' }
} as const

const stageLabelMap: Record<string, string> = {
  analysis: '阶段一：项目分析',
  code: '阶段二：项目编码',
  image: '阶段三：图片截取',
  fill: '阶段四：文档生成',
  export: '阶段四：文档导出',
  package: '交付打包'
}

const props = defineProps<{
  task: TaskRecord
}>()

const taskStore = useTaskStore()

type ArtifactItem = {
  key: string
  label: string
  path: string
  type: string
  stage: string
  isFinal: boolean
}

function nodeToArtifact(node: TaskNode, phaseName: string): ArtifactItem {
  return {
    key: `${node.id}:${node.outputId || node.outputName}`,
    label: node.outputName,
    path: node.outputId,
    type: node.outputType,
    stage: phaseName,
    isFinal: node.status === 'completed'
  }
}

function realArtifactToItem(artifact: TaskArtifact): ArtifactItem {
  return {
    key: `${artifact.stage}:${artifact.path}`,
    label: artifact.label,
    path: artifact.path,
    type: artifact.type,
    stage: stageLabelMap[artifact.stage] ?? artifact.stage,
    isFinal: artifact.isFinal
  }
}

const artifacts = computed(() => {
  const result = (props.task.result.artifacts ?? []).map(realArtifactToItem)

  if (props.task.result.archivePath) {
    result.push({
      key: `package:${props.task.result.archivePath}`,
      label: '交付压缩包',
      path: props.task.result.archivePath,
      type: 'package',
      stage: stageLabelMap.package,
      isFinal: true
    })
  }

  if (result.length) {
    return result
  }

  const fallback: ArtifactItem[] = []
  for (const phase of props.task.phases) {
    for (const node of phase.tasks) {
      if (node.status === 'completed') {
        fallback.push(nodeToArtifact(node, phase.name))
      }
    }
  }
  return fallback
})

async function copyPath(item: ArtifactItem) {
  const path = item.path || item.label
  if (!path) {
    ElMessage.warning('该产物暂无路径信息')
    return
  }
  await navigator.clipboard.writeText(path)
  ElMessage.success(`路径已复制：${path}`)
}

async function locatePath(item: ArtifactItem) {
  const path = item.path || null
  if (!path) {
    ElMessage.warning('该产物暂无可定位路径')
    return
  }
  await taskStore.openResultPath(path)
  ElMessage.success('定位操作已触发')
}
</script>

<template>
  <el-card shadow="never" class="artifact-card">
    <template #header>
      <span>任务产物</span>
      <el-tag type="info" size="small" style="margin-left: 8px">
        {{ artifacts.length }} 个
      </el-tag>
    </template>

    <!-- 无产物时的空状态 -->
    <el-empty v-if="artifacts.length === 0" description="任务完成后产物将显示在此处" :image-size="60" />

    <!-- 产物列表 -->
    <div v-else class="artifact-list">
      <div
        v-for="item in artifacts"
        :key="item.key"
        class="artifact-item"
      >
        <div class="artifact-info">
          <span class="artifact-icon">{{ typeConfig[item.type as keyof typeof typeConfig]?.icon ?? '📋' }}</span>
          <div class="artifact-meta">
            <div class="artifact-name">{{ item.label }}</div>
            <div class="artifact-phase">{{ item.stage }} · {{ typeConfig[item.type as keyof typeof typeConfig]?.label ?? item.type }}</div>
          </div>
        </div>

        <div class="artifact-actions">
          <el-tag :type="(typeConfig[item.type as keyof typeof typeConfig]?.tag ?? 'info') as any" size="small">
            {{ typeConfig[item.type as keyof typeof typeConfig]?.label ?? item.type }}
          </el-tag>
          <el-tag v-if="item.isFinal" type="success" effect="plain" size="small">最终产物</el-tag>
          <el-button link type="primary" size="small" @click="copyPath(item)">复制路径</el-button>
          <el-button link size="small" @click="locatePath(item)">定位文件</el-button>
        </div>
      </div>
    </div>
  </el-card>
</template>

<style scoped>
.artifact-card {
  margin-top: 16px;
}

/* 产物列表容器 */
.artifact-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

/* 单个产物条目 */
.artifact-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 10px 12px;
  border-radius: 6px;
  background: var(--el-fill-color-lighter);
  border: 1px solid var(--el-border-color-lighter);
  gap: 12px;
}

.artifact-info {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.artifact-icon {
  font-size: 20px;
  flex-shrink: 0;
}

.artifact-meta {
  min-width: 0;
}

.artifact-name {
  font-size: 13px;
  font-weight: 500;
  color: var(--el-text-color-primary);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.artifact-phase {
  font-size: 12px;
  color: var(--el-text-color-secondary);
  margin-top: 2px;
}

.artifact-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-shrink: 0;
  flex-wrap: wrap;
}
</style>
