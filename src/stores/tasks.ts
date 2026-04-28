import { defineStore } from 'pinia'
import { computed, ref } from 'vue'

import { createTask, deleteTask, getTask, listHistory, openPath, packageTask } from '@/tauri'
import type { BootstrapPayload, SystemType, TaskRecord } from '@/types'

export const useTaskStore = defineStore('tasks', () => {
  const currentTask = ref<TaskRecord | null>(null)
  const history = ref<TaskRecord[]>([])
  const isGenerating = computed(
    () => currentTask.value?.status === 'running' || currentTask.value?.status === 'pending'
  )
  let timer: number | null = null

  function hydrate(payload: BootstrapPayload) {
    currentTask.value = payload.currentTask
    history.value = payload.history
    if (isGenerating.value) {
      startPolling()
    }
  }

  async function refreshHistory() {
    history.value = await listHistory()
  }

  async function startTask(title: string, systemType: SystemType) {
    currentTask.value = await createTask(title, systemType)
    await refreshHistory()
    startPolling()
  }

  async function loadTask(taskId: string) {
    const task = await getTask(taskId)
    if (task) {
      currentTask.value = task
      if (task.status === 'running' || task.status === 'pending') {
        startPolling()
      } else {
        stopPolling()
      }
    }
  }

  async function removeTask(taskId: string) {
    await deleteTask(taskId)
    await refreshHistory()
    if (currentTask.value?.id === taskId) {
      currentTask.value = null
    }
  }

  async function packageCurrentTask() {
    if (!currentTask.value) {
      return
    }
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
    isGenerating,
    hydrate,
    refreshHistory,
    startTask,
    loadTask,
    removeTask,
    packageCurrentTask,
    openResultPath,
    startPolling,
    stopPolling
  }
})
