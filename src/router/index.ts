import { createRouter, createWebHashHistory } from 'vue-router'
import type { RouterHistory } from 'vue-router'
import { home, sections } from './sections'
import HomeView from '../views/HomeView.vue'
import SectionView from '../views/SectionView.vue'

export function createAppRouter(history: RouterHistory = createWebHashHistory()) {
  const router = createRouter({
    history,
    routes: [
      { path: home.path, component: HomeView, meta: { title: home.title } },
      ...sections.map(({ path, title, icon }) => ({
        path,
        component: SectionView,
        props: { title, icon },
        meta: { title },
      })),
      { path: '/:pathMatch(.*)*', redirect: '/' },
    ],
    scrollBehavior: () => ({ top: 0 }),
  })
  router.afterEach((route, _, failure) => {
    if (!failure) document.title = `${route.meta.title} | MK COFFEE`
  })
  return router
}
