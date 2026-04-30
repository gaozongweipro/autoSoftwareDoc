<script setup lang="ts">
import { computed, onMounted, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import { bootstrapApp } from '@/tauri'
import { useSettingsStore } from '@/stores/settings'
import { useTaskStore } from '@/stores/tasks'
import appIcon from '@/assets/app-icon.png'

const route = useRoute()
const router = useRouter()
const settingsStore = useSettingsStore()
const taskStore = useTaskStore()

const menuItems = [
  { label: '设置', path: '/settings/basic', icon: 'Setting' },
  { label: '历史记录', path: '/history', icon: 'Clock' }
]

const activeNav = computed(() => {
  if (route.path.startsWith('/settings')) return '/settings/basic'
  if (route.path.startsWith('/history')) return '/history'
  return '/'
})

async function initialize() {
  const payload = await bootstrapApp()
  settingsStore.hydrate(payload)
  taskStore.hydrate(payload)
  document.documentElement.dataset.theme = payload.system.theme
}

watch(
  () => settingsStore.system.theme,
  (theme) => {
    document.documentElement.dataset.theme = theme
  }
)

onMounted(() => {
  initialize()
})
</script>

<template>
  <div class="app-shell">
    <header class="app-header">
      <div class="brand">
        <div class="brand-mark">
          <img :src="appIcon" alt="Logo" />
        </div>
        <div>
          <div class="brand-title">软著自动生成系统</div>
          <div class="brand-subtitle">Tauri + Vue + Python Engine</div>
        </div>
      </div>
      <nav class="top-nav">
        <el-button
          v-for="item in menuItems"
          :key="item.path"
          class="top-nav-btn"
          :class="{ active: activeNav === item.path }"
          @click="router.push(item.path)"
        >
          <el-icon><component :is="item.icon" /></el-icon>
          {{ item.label }}
        </el-button>
      </nav>
    </header>

    <main class="app-main">
      <router-view />
    </main>
  </div>
</template>
