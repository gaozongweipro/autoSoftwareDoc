<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { ElMessage } from 'element-plus'

import { useTaskStore } from '@/stores/tasks'
import type { TaskRecord } from '@/types'

const taskStore = useTaskStore()
const keyword = ref('')
const detailVisible = ref(false)
const selectedTask = ref<TaskRecord | null>(null)

const filteredHistory = computed(() => {
  const query = keyword.value.trim().toLowerCase()
  if (!query) {
    return taskStore.history
  }
  return taskStore.history.filter((item) => {
    return (
      item.title.toLowerCase().includes(query) ||
      item.systemType.toLowerCase().includes(query) ||
      item.status.toLowerCase().includes(query)
    )
  })
})

onMounted(() => {
  taskStore.refreshHistory()
})

function openDetail(task: TaskRecord) {
  selectedTask.value = task
  detailVisible.value = true
}

async function useTask(task: TaskRecord) {
  await taskStore.loadTask(task.id)
  ElMessage.success('任务已加载到主控制台')
}

async function openPath(targetPath: string | null | undefined, label: string) {
  if (!targetPath) {
    ElMessage.warning(`${label}暂无可用内容`)
    return
  }
  await taskStore.openResultPath(targetPath)
  ElMessage.success(`${label}操作已触发`)
}
</script>

<template>
  <section>
    <div class="page-header">
      <div>
        <div class="page-title">历史记录</div>
        <div class="page-desc">查看一期本地任务记录，并回填到主控制台继续跟踪。</div>
      </div>
    </div>

    <el-card shadow="never">
      <template #header>
        <div style="display: flex; justify-content: space-between; align-items: center; gap: 16px">
          <span>任务列表（{{ filteredHistory.length }}）</span>
          <el-input v-model="keyword" placeholder="按标题 / 类型 / 状态筛选" clearable style="max-width: 320px" />
        </div>
      </template>
      <el-table :data="filteredHistory" empty-text="暂无历史任务">
        <el-table-column prop="title" label="系统标题" min-width="240" />
        <el-table-column prop="systemType" label="系统类型" width="120" />
        <el-table-column prop="status" label="状态" width="120" />
        <el-table-column prop="createdAt" label="创建时间" min-width="180" />
        <el-table-column prop="completedAt" label="完成时间" min-width="180" />
        <el-table-column label="操作" width="240">
          <template #default="{ row }">
            <div class="history-actions">
              <el-button link type="primary" @click="openDetail(row)">详情</el-button>
              <el-button link @click="useTask(row)">加载</el-button>
              <el-button link type="danger" @click="taskStore.removeTask(row.id)">删除</el-button>
            </div>
          </template>
        </el-table-column>
      </el-table>
    </el-card>

    <el-drawer v-model="detailVisible" title="历史任务详情" size="46%">
      <el-empty v-if="!selectedTask" description="未选择历史任务" />
      <template v-else>
        <el-descriptions :column="1" border>
          <el-descriptions-item label="系统标题">{{ selectedTask.title }}</el-descriptions-item>
          <el-descriptions-item label="系统类型">{{ selectedTask.systemType }}</el-descriptions-item>
          <el-descriptions-item label="任务状态">{{ selectedTask.status }}</el-descriptions-item>
          <el-descriptions-item label="创建时间">{{ selectedTask.createdAt }}</el-descriptions-item>
          <el-descriptions-item label="完成时间">{{ selectedTask.completedAt ?? '-' }}</el-descriptions-item>
          <el-descriptions-item label="预览地址">{{ selectedTask.result.previewUrl ?? '-' }}</el-descriptions-item>
          <el-descriptions-item label="产出目录">{{ selectedTask.result.outputDir ?? '-' }}</el-descriptions-item>
          <el-descriptions-item label="压缩包路径">{{ selectedTask.result.archivePath ?? '-' }}</el-descriptions-item>
          <el-descriptions-item label="引擎模式">{{ selectedTask.result.stats.engineMode }}</el-descriptions-item>
          <el-descriptions-item label="耗时">{{ selectedTask.result.stats.durationSeconds }} 秒</el-descriptions-item>
        </el-descriptions>

        <div class="settings-actions" style="margin: 16px 0">
          <el-button @click="useTask(selectedTask)">加载到主控制台</el-button>
          <el-button @click="openPath(selectedTask.result.outputDir, '产出目录')">定位产出目录</el-button>
          <el-button @click="openPath(selectedTask.result.archivePath, '压缩包路径')">定位压缩包</el-button>
        </div>

        <el-card shadow="never">
          <template #header>阶段执行明细</template>
          <el-collapse>
            <el-collapse-item
              v-for="phase in selectedTask.phases"
              :key="phase.id"
              :name="phase.id"
              :title="`${phase.name} / ${phase.status}`"
            >
              <div v-for="node in phase.tasks" :key="node.id" class="task-node">
                <div class="task-node-main">
                  <strong>{{ node.id }} {{ node.name }}</strong>
                  <span>{{ node.outputName }}</span>
                </div>
                <div class="task-node-actions">
                  <el-tag
                    :type="
                      node.status === 'completed'
                        ? 'success'
                        : node.status === 'running'
                          ? 'warning'
                          : node.status === 'failed'
                            ? 'danger'
                            : 'info'
                    "
                  >
                    {{ node.status }}
                  </el-tag>
                  <span>{{ node.progress }}%</span>
                </div>
              </div>
            </el-collapse-item>
          </el-collapse>
        </el-card>
      </template>
    </el-drawer>
  </section>
</template>
