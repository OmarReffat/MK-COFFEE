import { createRouter, createWebHashHistory } from 'vue-router'
import type { RouterHistory } from 'vue-router'
import { home, sections } from './sections'
import type { MessageKey } from '../localization'
import AdministrationView from '../views/AdministrationView.vue'
import HomeView from '../views/HomeView.vue'
import SectionView from '../views/SectionView.vue'
import PosView from '../views/PosView.vue'
import CatalogView from '../views/CatalogView.vue'
import OrdersView from '../views/OrdersView.vue'
import InventoryView from '../views/InventoryView.vue'
import InvoicesView from '../views/InvoicesView.vue'
import ChangePasswordView from '../views/ChangePasswordView.vue'
import ShopLedgerView from '../views/ShopLedgerView.vue'
import ReportsView from '../views/ReportsView.vue'
import ArchiveView from '../shop/ArchiveView.vue'
import MonthlyView from '../shop/MonthlyView.vue'
import TablesView from '../views/TablesView.vue'

declare module 'vue-router' {
  interface RouteMeta {
    title?: MessageKey
    permission?: string
    width?: 'standard' | 'full'
  }
}

const workspaces = new Map([
  ['/monthly', MonthlyView],
  ['/settings', AdministrationView], ['/tables', TablesView], ['/pos', PosView], ['/products', CatalogView],
  ['/purchases', ShopLedgerView], ['/expenses', ShopLedgerView], ['/reports', ReportsView],
  ['/orders', OrdersView], ['/invoices', InvoicesView], ['/inventory', InventoryView], ['/beans', CatalogView],
])

export function createAppRouter(history: RouterHistory = createWebHashHistory()) {
  return createRouter({
    history,
    routes: [
      { path: home.path, component: HomeView, meta: { title: home.title } },
      { path: '/catalog-archive', component: ArchiveView, meta: {title:'archiveTitle',permission:'cash.manage'} },
      { path: '/account/password', component: ChangePasswordView, meta: { title: 'changePassword' } },
      ...sections.map((section) => ({
        path: section.path,
        component: workspaces.get(section.path) ?? SectionView,
        props: workspaces.has(section.path) ? false : { title: section.title, icon: section.icon },
        meta: { title: section.title, permission: section.permission, width: 'width' in section ? section.width : 'standard' as const },
      })),
      { path: '/:pathMatch(.*)*', redirect: '/' },
    ],
    scrollBehavior: (_, __, savedPosition) => savedPosition ?? { top: 0 },
  })
}
