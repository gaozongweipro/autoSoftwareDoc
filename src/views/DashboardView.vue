<script setup lang="ts">
import { computed, reactive, ref } from 'vue'
import { ElMessage } from 'element-plus'

import { useTaskStore } from '@/stores/tasks'
import type { SystemType, TaskNode } from '@/types'

const taskStore = useTaskStore()
const form = reactive({
  title: '',
  systemType: 'web' as SystemType
})
const selectedNode = ref<TaskNode | null>(null)
const selectedPhaseName = ref('')
const detailVisible = ref(false)
const packaging = ref(false)

const systemTypeOptions = [
  { label: 'Web端', value: 'web' },
  { label: '移动端', value: 'mobile' },
  { label: '桌面端', value: 'desktop' }
]

const statusTypeMap = {
  pending: 'info',
  running: 'warning',
  completed: 'success',
  failed: 'danger'
} as const

const currentStats = computed(() => taskStore.currentTask?.result.stats)

async function handleGenerate() {
  if (!form.title.trim()) {
    ElMessage.warning('请输入系统标题')
    return
  }
  await taskStore.startTask(form.title.trim(), form.systemType)
  ElMessage.success('一期模拟任务已启动')
}

function openNodeDetail(node: TaskNode, phaseName: string) {
  selectedNode.value = node
  selectedPhaseName.value = phaseName
  detailVisible.value = true
}

async function handlePackage() {
  if (!taskStore.currentTask) {
    ElMessage.warning('当前没有可打包任务')
    return
  }
  packaging.value = true
  try {
    await taskStore.packageCurrentTask()
    ElMessage.success('打包路径已生成')
  } finally {
    packaging.value = false
  }
}

async function copyText(text: string | null | undefined, label: string) {
  if (!text) {
    ElMessage.warning(`${label}暂无可用内容`)
    return
  }
  await navigator.clipboard.writeText(text)
  ElMessage.success(`${label}已复制`)
}

async function openPath(targetPath: string | null | undefined, label: string) {
  if (!targetPath) {
    ElMessage.warning(`${label}暂无可用内容`)
    return
  }
  await taskStore.openResultPath(targetPath)
  ElMessage.success(`${label}操作已触发`)
}

async function refreshCurrentTask() {
  if (!taskStore.currentTask) {
    return
  }
  await taskStore.loadTask(taskStore.currentTask.id)
  ElMessage.success('任务状态已刷新')
}

const nodeSummary = computed(() => {
  if (!selectedNode.value) {
    return ''
  }
  if (selectedNode.value.status === 'completed') {
    return `节点 ${selectedNode.value.id} 已完成，可在二期接入真实文档预览与编辑。`
  }
  if (selectedNode.value.status === 'running') {
    return `节点 ${selectedNode.value.id} 正在执行中，当前进度 ${selectedNode.value.progress}%。`
  }
  if (selectedNode.value.status === 'failed') {
    return `节点 ${selectedNode.value.id} 执行失败，二期会补重试与建议输入。`
  }
  return `节点 ${selectedNode.value.id} 尚未开始。`
})
</script>

<template>
  <section>
    <div class="page-header">
      <div>
        <div class="page-title">主控制台</div>
        <div class="page-desc">一期已打通任务创建、进度展示、历史记录和本地保存闭环。</div>
      </div>
      <el-tag :type="taskStore.isGenerating ? 'warning' : 'success'">
        {{ taskStore.isGenerating ? '任务执行中' : '就绪' }}
      </el-tag>
    </div>

    <div class="panel-grid two-cols">
      <el-card shadow="never">
        <template #header>输入区域</template>
        <el-form label-width="100px">
          <el-form-item label="系统标题">
            <el-input v-model="form.title" placeholder="请输入软件著作权名称" />
          </el-form-item>
          <el-form-item label="系统类型">
            <el-select v-model="form.systemType" style="width: 100%">
              <el-option
                v-for="option in systemTypeOptions"
                :key="option.value"
                :label="option.label"
                :value="option.value"
              />
            </el-select>
          </el-form-item>
          <div class="settings-actions">
            <el-button type="primary" :loading="taskStore.isGenerating" @click="handleGenerate">
              开始生成
            </el-button>
          </div>
        </el-form>
      </el-card>

      <el-card shadow="never">
        <template #header>执行结果</template>
        <div class="stats-grid" style="margin-bottom: 16px">
          <div class="stat-item">
            <div class="stat-label">预览地址</div>
            <div class="stat-value">{{ taskStore.currentTask?.result.previewUrl ?? '-' }}</div>
          </div>
          <div class="stat-item">
            <div class="stat-label">产出目录</div>
            <div class="stat-value">{{ taskStore.currentTask?.result.outputDir ?? '-' }}</div>
          </div>
          <div class="stat-item">
            <div class="stat-label">引擎模式</div>
            <div class="stat-value">{{ taskStore.currentTask?.result.stats.engineMode ?? '-' }}</div>
          </div>
          <div class="stat-item">
            <div class="stat-label">耗时</div>
            <div class="stat-value">
              {{ taskStore.currentTask?.result.stats.durationSeconds ?? 0 }} 秒
            </div>
          </div>
        </div>
        <div class="stats-grid">
          <div class="stat-item">
            <div class="stat-label">压缩包路径</div>
            <div class="stat-value">{{ taskStore.currentTask?.result.archivePath ?? '-' }}</div>
          </div>
          <div class="stat-item">
            <div class="stat-label">AI 调用次数</div>
            <div class="stat-value">{{ currentStats?.aiCalls ?? 0 }}</div>
          </div>
          <div class="stat-item">
            <div class="stat-label">Token 消耗</div>
            <div class="stat-value">{{ currentStats?.tokenUsage ?? 0 }}</div>
          </div>
          <div class="stat-item">
            <div class="stat-label">任务状态</div>
            <div class="stat-value">{{ taskStore.currentTask?.status ?? '-' }}</div>
          </div>
        </div>
        <div class="settings-actions" style="margin-top: 16px">
          <el-button @click="refreshCurrentTask" :disabled="!taskStore.currentTask">刷新状态</el-button>
          <el-button @click="copyText(taskStore.currentTask?.result.previewUrl, '预览地址')" :disabled="!taskStore.currentTask?.result.previewUrl">
            复制预览地址
          </el-button>
          <el-button @click="copyText(taskStore.currentTask?.result.outputDir, '产出目录')" :disabled="!taskStore.currentTask?.result.outputDir">
            复制产出目录
          </el-button>
          <el-button @click="openPath(taskStore.currentTask?.result.outputDir, '产出目录')" :disabled="!taskStore.currentTask?.result.outputDir">
            定位产出目录
          </el-button>
          <el-button type="primary" :loading="packaging" @click="handlePackage" :disabled="!taskStore.currentTask">
            生成打包路径
          </el-button>
          <el-button @click="openPath(taskStore.currentTask?.result.archivePath, '压缩包路径')" :disabled="!taskStore.currentTask?.result.archivePath">
            定位压缩包
          </el-button>
        </div>
      </el-card>
    </div>

    <el-card shadow="never" style="margin-top: 16px">
      <template #header>执行过程</template>
      <el-empty v-if="!taskStore.currentTask" description="尚未创建任务" />
      <el-timeline v-else>
        <el-timeline-item
          v-for="phase in taskStore.currentTask.phases"
          :key="phase.id"
          :type="statusTypeMap[phase.status]"
          placement="top"
        >
          <template #dot>
            <el-tag :type="statusTypeMap[phase.status]">{{ phase.status }}</el-tag>
          </template>
          <el-card shadow="never">
            <template #header>
              <div style="display: flex; justify-content: space-between; align-items: center">
                <span>{{ phase.name }}</span>
                <el-tag :type="statusTypeMap[phase.status]">{{ phase.status }}</el-tag>
              </div>
            </template>
            <div v-for="node in phase.tasks" :key="node.id" class="task-node">
              <div class="task-node-main">
                <strong>{{ node.name }}</strong>
                <span>{{ node.outputName }}</span>
                <el-progress
                  :percentage="node.progress"
                  :status="node.status === 'failed' ? 'exception' : undefined"
                />
              </div>
              <div class="task-node-actions">
                <el-button
                  link
                  type="primary"
                  @click="openNodeDetail(node, phase.name)"
                >
                  查看详情
                </el-button>
                <el-tag :type="statusTypeMap[node.status]">{{ node.status }}</el-tag>
              </div>
            </div>
          </el-card>
        </el-timeline-item>
      </el-timeline>
    </el-card>

    <el-card shadow="never" style="margin-top: 16px">
      <template #header>历史记录</template>
      <el-table :data="taskStore.history" empty-text="暂无历史任务">
        <el-table-column prop="title" label="系统标题" min-width="220" />
        <el-table-column prop="systemType" label="系统类型" width="120" />
        <el-table-column prop="status" label="状态" width="120" />
        <el-table-column prop="updatedAt" label="更新时间" min-width="180" />
        <el-table-column label="操作" width="180">
          <template #default="{ row }">
            <div class="history-actions">
              <el-button link type="primary" @click="taskStore.loadTask(row.id)">查看</el-button>
              <el-button link type="danger" @click="taskStore.removeTask(row.id)">删除</el-button>
            </div>
          </template>
        </el-table-column>
      </el-table>
    </el-card>

    <el-drawer v-model="detailVisible" title="任务节点详情" size="40%">
      <el-empty v-if="!selectedNode" description="未选择任务节点" />
      <template v-else>
        <el-descriptions :column="1" border>
          <el-descriptions-item label="阶段">{{ selectedPhaseName }}</el-descriptions-item>
          <el-descriptions-item label="节点编号">{{ selectedNode.id }}</el-descriptions-item>
          <el-descriptions-item label="节点名称">{{ selectedNode.name }}</el-descriptions-item>
          <el-descriptions-item label="产出名称">{{ selectedNode.outputName }}</el-descriptions-item>
          <el-descriptions-item label="产出类型">{{ selectedNode.outputType }}</el-descriptions-item>
          <el-descriptions-item label="状态">
            <el-tag :type="statusTypeMap[selectedNode.status]">{{ selectedNode.status }}</el-tag>
          </el-descriptions-item>
          <el-descriptions-item label="进度">
            <el-progress :percentage="selectedNode.progress" />
          </el-descriptions-item>
        </el-descriptions>
        <el-card shadow="never" style="margin-top: 16px">
          <template #header>一期说明</template>
          <div>{{ nodeSummary }}</div>
        </el-card>
      </template>
    </el-drawer>
  </section>
</template>
