import { createRouter, createWebHashHistory } from 'vue-router'

import DashboardView from '@/views/DashboardView.vue'
import HistoryView from '@/views/HistoryView.vue'
import SettingsLayout from '@/views/SettingsLayout.vue'
import BasicSettingsView from '@/views/settings/BasicSettingsView.vue'
import TemplateSettingsView from '@/views/settings/TemplateSettingsView.vue'
import AISettingsView from '@/views/settings/AISettingsView.vue'
import NotesSettingsView from '@/views/settings/NotesSettingsView.vue'
import SystemSettingsView from '@/views/settings/SystemSettingsView.vue'

const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    {
      path: '/',
      name: 'dashboard',
      component: DashboardView
    },
    {
      path: '/settings',
      component: SettingsLayout,
      children: [
        {
          path: '',
          redirect: '/settings/basic'
        },
        {
          path: 'basic',
          component: BasicSettingsView
        },
        {
          path: 'templates',
          component: TemplateSettingsView
        },
        {
          path: 'ai',
          component: AISettingsView
        },
        {
          path: 'notes',
          component: NotesSettingsView
        },
        {
          path: 'system',
          component: SystemSettingsView
        }
      ]
    },
    {
      path: '/history',
      name: 'history',
      component: HistoryView
    }
  ]
})

export default router
