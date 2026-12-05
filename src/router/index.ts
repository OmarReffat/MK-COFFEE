import { createRouter, createWebHashHistory } from 'vue-router'
import type { RouterHistory } from 'vue-router'
import { home, sections } from './sections'
import type { MessageKey } from '../localization'
import HomeView from '../views/HomeView.vue'
import SectionView from '../views/SectionView.vue'

declare module 'vue-router' {
  interface RouteMeta {
    title?: MessageKey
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
        component: SectionView,
        props: { title: section.title, icon: section.icon },
        meta: { title: section.title, width: 'width' in section ? section.width : 'standard' as const },
      })),
      { path: '/:pathMatch(.*)*', redirect: '/' },
    ],
    scrollBehavior: (_, __, savedPosition) => savedPosition ?? { top: 0 },
  })
}
