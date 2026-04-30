<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import { useRouter } from 'vue-router'

import { useTaskStore } from '@/stores/tasks'
import ArtifactList from '@/views/ArtifactList.vue'
import type { TaskRecord } from '@/types'

const taskStore = useTaskStore()
const router = useRouter()
const keyword = ref('')
const detailVisible = ref(false)
const selectedTask = ref<TaskRecord | null>(null)

// 排序方向：desc = 最新优先，asc = 最早优先
const sortOrder = ref<'desc' | 'asc'>('desc')

// 过滤 + 排序后的历史列表
const filteredHistory = computed(() => {
  const query = keyword.value.trim().toLowerCase()
  let list = taskStore.history.filter((item) => {
    if (!query) return true
    return (
      item.title.toLowerCase().includes(query) ||
      item.systemType.toLowerCase().includes(query) ||
      item.status.toLowerCase().includes(query)
    )
  })
  // 按创建时间排序
  list = [...list].sort((a, b) => {
    const diff = new Date(a.createdAt).getTime() - new Date(b.createdAt).getTime()
    return sortOrder.value === 'desc' ? -diff : diff
  })
  return list
})

// 失败任务高亮样式
function getRowClass({ row }: { row: TaskRecord }) {
  return row.status === 'failed' ? 'row-failed' : ''
}

onMounted(() => {
  taskStore.refreshHistory()
})

function openDetail(task: TaskRecord) {
  selectedTask.value = task
  detailVisible.value = true
}

function canRetry(task: TaskRecord) {
  return taskStore.canRetryTaskStatus(task.status)
}

async function useTask(task: TaskRecord) {
  await taskStore.loadTask(task.id)
  ElMessage.success('任务已加载到主控制台')
  detailVisible.value = false
}

async function handleRetry(task: TaskRecord) {
  const started = await taskStore.retryTask(task.id)
  await taskStore.loadTask(task.id)
  selectedTask.value = taskStore.currentTask
  if (started) {
    ElMessage.success('任务已重新启动')
  }
}

// 带二次确认的删除
async function handleDelete(taskId: string, title: string) {
  try {
    await ElMessageBox.confirm(
      `确定删除任务「${title}」吗？删除后不可恢复。`,
      '删除确认',
      {
        confirmButtonText: '确定删除',
        cancelButtonText: '取消',
        type: 'warning',
        confirmButtonClass: 'el-button--danger'
      }
    )
    await taskStore.removeTask(taskId)
    ElMessage.success('任务已删除')
    // 如果删除的是当前预览中的任务，关闭抽屉
    if (selectedTask.value?.id === taskId) {
      detailVisible.value = false
      selectedTask.value = null
    }
  } catch {
    // 取消删除，不做任何处理
  }
}

async function openPath(targetPath: string | null | undefined, label: string) {
  if (!targetPath) {
    ElMessage.warning(`${label}暂无可用内容`)
    return
  }
  await taskStore.openResultPath(targetPath)
  ElMessage.success(`${label}操作已触发`)
}

// 切换排序
function toggleSort() {
  sortOrder.value = sortOrder.value === 'desc' ? 'asc' : 'desc'
}
</script>

<template>
  <section>
    <div class="page-header">
      <div>
        <div class="page-title">历史记录</div>
        <div class="page-desc">查看本地任务记录，支持回填到主控制台继续跟踪。</div>
      </div>
      <el-button type="primary" plain @click="router.push('/')">
        <el-icon><House /></el-icon>
        返回首页
      </el-button>
    </div>

    <el-card shadow="never">
      <template #header>
        <div style="display: flex; justify-content: space-between; align-items: center; gap: 16px">
          <span>任务列表（{{ filteredHistory.length }}）</span>
          <div style="display: flex; gap: 10px; align-items: center">
            <!-- 排序切换按钮 -->
            <el-button size="small" @click="toggleSort">
              {{ sortOrder === 'desc' ? '⬇ 最新优先' : '⬆ 最早优先' }}
            </el-button>
            <el-input
              v-model="keyword"
              placeholder="按标题 / 类型 / 状态筛选"
              clearable
              style="max-width: 280px"
            />
          </div>
        </div>
      </template>

      <el-empty
        v-if="!filteredHistory.length"
        description="暂无历史任务，生成完成后会自动保存到这里。"
        :image-size="88"
      >
        <el-button type="primary" @click="router.push('/')">返回首页创建任务</el-button>
      </el-empty>

      <el-table
        v-else
        :data="filteredHistory"
        empty-text="暂无历史任务"
        :row-class-name="getRowClass"
      >
        <el-table-column prop="title" label="系统标题" min-width="240" />
        <el-table-column prop="systemType" label="系统类型" width="100" />
        <el-table-column label="状态" width="120">
          <template #default="{ row }">
            <el-tag
              :type="row.status === 'completed' ? 'success' : row.status === 'failed' ? 'danger' : row.status === 'running' ? 'warning' : 'info'"
              size="small"
            >
              {{ row.status }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="createdAt" label="创建时间" min-width="180" />
        <el-table-column prop="completedAt" label="完成时间" min-width="180">
          <template #default="{ row }">{{ row.completedAt ?? '-' }}</template>
        </el-table-column>
        <el-table-column label="操作" width="260">
          <template #default="{ row }">
            <div class="history-actions">
              <el-button link type="primary" @click="openDetail(row)">详情</el-button>
              <el-button link @click="useTask(row)">加载</el-button>
              <el-button v-if="canRetry(row)" link type="warning" @click="handleRetry(row)">重试</el-button>
              <el-button link type="danger" @click="handleDelete(row.id, row.title)">删除</el-button>
            </div>
          </template>
        </el-table-column>
      </el-table>
    </el-card>

    <!-- 历史任务详情抽屉 -->
    <el-drawer v-model="detailVisible" title="历史任务详情" size="46%">
      <el-empty v-if="!selectedTask" description="未选择历史任务" />
      <template v-else>
        <el-descriptions :column="1" border>
          <el-descriptions-item label="系统标题">{{ selectedTask.title }}</el-descriptions-item>
          <el-descriptions-item label="系统类型">{{ selectedTask.systemType }}</el-descriptions-item>
          <el-descriptions-item label="任务状态">
            <el-tag
              :type="selectedTask.status === 'completed' ? 'success' : selectedTask.status === 'failed' ? 'danger' : 'info'"
            >
              {{ selectedTask.status }}
            </el-tag>
          </el-descriptions-item>
          <el-descriptions-item label="创建时间">{{ selectedTask.createdAt }}</el-descriptions-item>
          <el-descriptions-item label="完成时间">{{ selectedTask.completedAt ?? '-' }}</el-descriptions-item>
          <el-descriptions-item label="预览地址">{{ selectedTask.result.previewUrl ?? '-' }}</el-descriptions-item>
          <el-descriptions-item label="产出目录">{{ selectedTask.result.outputDir ?? '-' }}</el-descriptions-item>
          <el-descriptions-item label="压缩包路径">{{ selectedTask.result.archivePath ?? '-' }}</el-descriptions-item>
          <el-descriptions-item label="引擎模式">{{ selectedTask.result.stats.engineMode }}</el-descriptions-item>
          <el-descriptions-item label="耗时">{{ selectedTask.result.stats.durationSeconds }} 秒</el-descriptions-item>
        </el-descriptions>

        <div class="settings-actions" style="margin: 16px 0">
          <el-button type="primary" @click="useTask(selectedTask)">加载到主控制台</el-button>
          <el-button v-if="canRetry(selectedTask)" type="warning" @click="handleRetry(selectedTask)">重试任务</el-button>
          <el-button @click="openPath(selectedTask.result.outputDir, '产出目录')">定位产出目录</el-button>
          <el-button @click="openPath(selectedTask.result.archivePath, '压缩包路径')">定位压缩包</el-button>
          <el-button type="danger" @click="handleDelete(selectedTask.id, selectedTask.title)">删除任务</el-button>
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

        <ArtifactList :task="selectedTask" />
      </template>
    </el-drawer>
  </section>
</template>

<style scoped>
.page-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  margin-bottom: 16px;
}

.page-title {
  font-size: 20px;
  font-weight: 700;
  color: var(--el-text-color-primary);
}

.page-desc {
  margin-top: 6px;
  color: var(--el-text-color-secondary);
  font-size: 13px;
}

.history-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

/* 失败任务行的背景色高亮 */
:deep(.row-failed) {
  --el-table-tr-bg-color: var(--el-color-danger-light-9);
}
</style>
