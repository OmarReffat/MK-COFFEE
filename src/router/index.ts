import { createRouter, createWebHashHistory } from 'vue-router'
import type { RouterHistory } from 'vue-router'
import { home, sections } from './sections'
import type { MessageKey } from '../localization'
import AdministrationView from '../views/AdministrationView.vue'
import HomeView from '../views/HomeView.vue'
import SectionView from '../views/SectionView.vue'
import TablesView from '../views/TablesView.vue'

declare module 'vue-router' {
  interface RouteMeta {
    title?: MessageKey
    permission?: string
    width?: 'standard' | 'full'
  }
}

export function createAppRouter(history: RouterHistory = createWebHashHistory()) {
  return createRouter({
    history,
    routes: [
      { path: home.path, component: HomeView, meta: { title: home.title } },
      ...sections.map((section) => ({
        path: section.path,
        component: section.path === '/settings' ? AdministrationView : section.path === '/tables' ? TablesView : SectionView,
        props: section.path === '/settings' || section.path === '/tables' ? false : { title: section.title, icon: section.icon },
        meta: { title: section.title, permission: section.permission, width: 'width' in section ? section.width : 'standard' as const },
      })),
      { path: '/:pathMatch(.*)*', redirect: '/' },
    ],
    scrollBehavior: (_, __, savedPosition) => savedPosition ?? { top: 0 },
  })
}
