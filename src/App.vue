<script setup lang="ts">
import { onMounted, watch } from 'vue'
import { useRoute } from 'vue-router'

import { bootstrapApp } from '@/tauri'
import { useSettingsStore } from '@/stores/settings'
import { useTaskStore } from '@/stores/tasks'

const route = useRoute()
const settingsStore = useSettingsStore()
const taskStore = useTaskStore()

const menuItems = [
  { label: '主控制台', path: '/' },
  { label: '设置中心', path: '/settings/basic' },
  { label: '历史记录', path: '/history' }
]

async function initialize() {
  const payload = await bootstrapApp()
  settingsStore.hydrate(payload)
  taskStore.hydrate(payload)
  document.documentElement.dataset.theme = payload.system.theme
}

function toggleTheme() {
  settingsStore.system.theme = settingsStore.isDark ? 'light' : 'dark'
  settingsStore.saveSystem()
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
        <div class="brand-mark">软</div>
        <div>
          <div class="brand-title">软著自动生成系统</div>
          <div class="brand-subtitle">Tauri + Vue + Python Engine</div>
        </div>
      </div>
      <div class="header-actions">
        <el-tag type="info">{{ settingsStore.runtimeMessage }}</el-tag>
        <el-button @click="toggleTheme">
          {{ settingsStore.isDark ? '切换亮色' : '切换暗色' }}
        </el-button>
      </div>
    </header>

    <aside class="app-sidebar">
      <router-link
        v-for="item in menuItems"
        :key="item.path"
        :to="item.path"
        class="nav-item"
        :class="{ active: route.path.startsWith(item.path) && item.path !== '/' || route.path === item.path }"
      >
        {{ item.label }}
      </router-link>
    </aside>

    <main class="app-main">
      <router-view />
    </main>
  </div>
</template>
