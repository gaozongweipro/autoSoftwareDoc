<script setup lang="ts">
const tabs = [
  { label: '基本信息', path: '/settings/basic' },
  { label: '模板配置', path: '/settings/templates' },
  { label: 'AI Agent', path: '/settings/ai' },
  { label: '备注信息', path: '/settings/notes' },
  { label: '系统设置', path: '/settings/system' }
]
</script>

<template>
  <section>
    <div class="page-header">
      <div>
        <div class="page-title">设置中心</div>
        <div class="page-desc">一期已经完成本地配置持久化与基础设置管理。</div>
      </div>
    </div>

    <div class="settings-tabs">
      <router-link
        v-for="tab in tabs"
        :key="tab.path"
        :to="tab.path"
        class="settings-tab"
        active-class="active"
      >
        {{ tab.label }}
      </router-link>
    </div>

    <router-view />
  </section>
</template>
