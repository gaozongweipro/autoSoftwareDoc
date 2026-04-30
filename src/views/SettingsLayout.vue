<script setup lang="ts">
import { computed } from 'vue'
import { useRoute, useRouter } from 'vue-router'

const router = useRouter()
const route = useRoute()

const tabs = [
  { label: '基本信息', path: '/settings/basic', icon: 'User' },
  { label: '模板管理', path: '/settings/templates', icon: 'DocumentCopy' },
  { label: 'AI配置', path: '/settings/ai', icon: 'Cpu' },
  { label: '备注信息', path: '/settings/notes', icon: 'EditPen' },
  { label: '系统设置', path: '/settings/system', icon: 'Setting' }
]

const activeTab = computed(() => tabs.find((tab) => route.path.startsWith(tab.path)) ?? tabs[0])
</script>

<template>
  <section class="settings-page">
    <div class="settings-shell">
      <div class="settings-topbar">
        <button type="button" class="settings-back-link" @click="router.push('/')">
          <el-icon><ArrowLeft /></el-icon>
          <span>返回主界面</span>
        </button>

        <div class="settings-title-block">
          <div class="settings-title">配置</div>
          <div class="settings-subtitle">{{ activeTab.label }}与系统运行参数管理</div>
        </div>
      </div>

      <div class="settings-workspace">
        <aside class="settings-sidebar">
          <router-link
            v-for="tab in tabs"
            :key="tab.path"
            :to="tab.path"
            class="settings-nav-item"
            active-class="active"
          >
            <el-icon><component :is="tab.icon" /></el-icon>
            <span>{{ tab.label }}</span>
          </router-link>
        </aside>

        <div class="settings-content-shell">
          <router-view />
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.settings-page {
  height: 100%;
  min-height: 0;
  overflow: hidden;
}

.settings-shell {
  height: 100%;
  display: flex;
  flex-direction: column;
  border-radius: 28px;
  border: 1px solid #e5e7eb;
  background:
    radial-gradient(circle at top right, rgba(37, 99, 235, 0.08), transparent 32%),
    linear-gradient(180deg, #ffffff 0%, #fbfdff 100%);
  box-shadow: 0 18px 42px rgba(15, 23, 42, 0.06);
  overflow: hidden;
}

.settings-topbar {
  display: flex;
  align-items: center;
  gap: 18px;
  padding: 22px 26px 18px;
  border-bottom: 1px solid #e8edf5;
}

.settings-back-link {
  height: 42px;
  padding: 0 16px;
  display: inline-flex;
  align-items: center;
  gap: 8px;
  border: 1px solid #dbe3f0;
  border-radius: 14px;
  background: #ffffff;
  color: #334155;
  font-size: 14px;
  font-weight: 600;
  cursor: pointer;
  transition: all 0.2s ease;
}

.settings-back-link:hover {
  border-color: #bfd3ff;
  color: #2563eb;
}

.settings-title-block {
  min-width: 0;
}

.settings-title {
  font-size: 28px;
  font-weight: 800;
  line-height: 1.1;
  color: #0f172a;
}

.settings-subtitle {
  margin-top: 6px;
  color: #64748b;
  font-size: 14px;
}

.settings-workspace {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: 220px minmax(0, 1fr);
}

.settings-sidebar {
  padding: 18px 14px;
  border-right: 1px solid #e8edf5;
  background: linear-gradient(180deg, #fcfdff 0%, #f7faff 100%);
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.settings-nav-item {
  position: relative;
  min-height: 48px;
  padding: 0 16px;
  display: flex;
  align-items: center;
  gap: 12px;
  border-radius: 14px;
  color: #475569;
  text-decoration: none;
  font-size: 15px;
  font-weight: 600;
  transition: all 0.2s ease;
}

.settings-nav-item:hover {
  background: #f3f7ff;
  color: #2563eb;
}

.settings-nav-item.active {
  background: #eff6ff;
  color: #2563eb;
}

.settings-nav-item.active::before {
  content: '';
  position: absolute;
  left: 0;
  top: 10px;
  bottom: 10px;
  width: 4px;
  border-radius: 999px;
  background: linear-gradient(180deg, #3b82f6 0%, #2563eb 100%);
}

.settings-content-shell {
  min-width: 0;
  min-height: 0;
  overflow: auto;
  padding: 22px 24px 24px;
}

.settings-content-shell :deep(.el-card) {
  border: 1px solid #e5e7eb;
  border-radius: 22px;
  background: rgba(255, 255, 255, 0.96);
  box-shadow: 0 10px 30px rgba(15, 23, 42, 0.04);
}

.settings-content-shell :deep(.el-card__header) {
  padding: 18px 22px;
  border-bottom-color: #eef2f7;
  font-size: 16px;
  font-weight: 700;
  color: #111827;
}

.settings-content-shell :deep(.el-card__body) {
  padding: 22px;
}

.settings-content-shell :deep(.el-input__wrapper),
.settings-content-shell :deep(.el-textarea__inner),
.settings-content-shell :deep(.el-select__wrapper) {
  border-radius: 14px;
  box-shadow: inset 0 0 0 1px #d9e2ef;
}

.settings-content-shell :deep(.el-table) {
  border-radius: 16px;
  overflow: hidden;
}

@media (max-width: 1080px) {
  .settings-workspace {
    grid-template-columns: 1fr;
  }

  .settings-sidebar {
    padding: 14px 18px;
    border-right: 0;
    border-bottom: 1px solid #e8edf5;
    flex-direction: row;
    overflow-x: auto;
  }

  .settings-nav-item {
    flex: 0 0 auto;
    min-width: 124px;
    justify-content: center;
  }

  .settings-nav-item.active::before {
    left: 14px;
    right: 14px;
    top: auto;
    bottom: 0;
    width: auto;
    height: 4px;
  }
}

@media (max-width: 720px) {
  .settings-shell {
    border-radius: 22px;
  }

  .settings-topbar {
    flex-direction: column;
    align-items: flex-start;
    padding: 18px;
  }

  .settings-content-shell {
    padding: 16px;
  }
}
</style>
