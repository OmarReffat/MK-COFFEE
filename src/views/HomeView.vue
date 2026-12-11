<script setup lang="ts">
import { LayoutGrid, MoveUpLeft } from '@lucide/vue'
import { computed, inject } from 'vue'
import { canAccess } from '../auth/permissions'
import { t } from '../localization'
import Dashboard from '../shop/ShopDashboard.vue'
import { sections } from '../router/sections'

const allowed = inject(canAccess, () => false)
const visibleSections = computed(() => sections.filter(section => allowed(section.permission)))
</script>

<template>
  <div class="dashboard">
    <section class="dashboard-hero">
      <div class="relative z-1 min-w-0">
        <span class="hero-brand" dir="ltr">MK COFFEE</span>
        <h1>{{ t('home') }}</h1>
        <p>{{ t('chooseSection') }}</p>
      </div>
    </section>

    <Dashboard v-if="allowed('reports.sales.read')" />

    <section v-if="visibleSections.length" class="surface dashboard-panel" aria-labelledby="quick-actions">
      <h2 id="quick-actions" class="panel-heading"><LayoutGrid :size="19" aria-hidden="true" />{{ t('quickActions') }}</h2>
      <ul class="quick-grid">
        <li v-if="allowed('purchases.manage')"><RouterLink :to="{path:'/purchases',query:{new:'1'}}" class="quick-link">{{ t('newPurchase') }}</RouterLink></li>
        <li v-if="allowed('expenses.manage')"><RouterLink :to="{path:'/expenses',query:{new:'1'}}" class="quick-link">{{ t('newExpense') }}</RouterLink></li>
        <li v-for="section in visibleSections" :key="section.path">
          <RouterLink :to="section.path" class="quick-link">
            <span class="module-icon"><component :is="section.icon" :size="20" aria-hidden="true" /></span>
            <span>{{ t(section.title) }}</span>
            <MoveUpLeft class="quick-arrow ltr:-scale-x-100" :size="15" aria-hidden="true" />
          </RouterLink>
        </li>
      </ul>
    </section>

  </div>
</template>
