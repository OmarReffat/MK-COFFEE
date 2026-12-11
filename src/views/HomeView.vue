<script setup lang="ts">
import { Armchair, Boxes, ClipboardList, CreditCard, LayoutGrid, PackagePlus, ShoppingCart, TrendingUp } from '@lucide/vue'
import { computed, inject } from 'vue'
import { canAccess } from '../auth/permissions'
import { t } from '../localization'
import Dashboard from '../shop/ShopDashboard.vue'

const allowed = inject(canAccess, () => false)
const actions = [
  { title: 'pos', path: '/pos', permission: 'pos.sell', icon: ShoppingCart },
  { title: 'tables', path: '/tables', permission: 'tables.manage', icon: Armchair },
  { title: 'newPurchase', path: '/purchases', query: { new: '1' }, permission: 'purchases.manage', icon: ClipboardList },
  { title: 'newExpense', path: '/expenses', query: { new: '1' }, permission: 'expenses.manage', icon: CreditCard },
  { title: 'stockManage', path: '/inventory', query: { adjust: '1' }, permission: 'inventory.adjust', icon: PackagePlus },
  { title: 'inventory', path: '/inventory', permission: 'inventory.read', icon: Boxes },
  { title: 'reports', path: '/reports', permission: 'reports.sales.read', icon: TrendingUp },
] as const
const visibleActions = computed(() => actions.filter(action => allowed(action.permission)))
</script>

<template>
  <div class="dashboard">
    <section class="dashboard-hero">
      <div class="relative z-1 min-w-0">
        <span class="hero-brand" dir="ltr">MK COFFEE</span>
        <h1>{{ t('home') }}</h1>
      </div>
    </section>
    <section v-if="visibleActions.length" class="surface dashboard-panel" aria-labelledby="quick-actions">
      <h2 id="quick-actions" class="panel-heading"><LayoutGrid :size="19" aria-hidden="true" />{{ t('quickActions') }}</h2>
      <ul class="quick-grid shop-shortcuts">
        <li v-for="action in visibleActions" :key="action.title">
          <RouterLink :to="{path: action.path, query: 'query' in action ? action.query : undefined }" class="quick-link">
            <span class="module-icon"><component :is="action.icon" :size="20" aria-hidden="true" /></span>
            <span>{{ t(action.title) }}</span>
          </RouterLink>
        </li>
      </ul>
    </section>
    <Dashboard v-if="allowed('reports.sales.read')" />
  </div>
</template>
