<script setup lang="ts">
import { Activity, Boxes, LayoutGrid, MoveUpLeft } from '@lucide/vue'
import { computed, inject } from 'vue'
import { canAccess } from '../auth/permissions'
import { t } from '../localization'
import { sections } from '../router/sections'

const allowed = inject(canAccess, () => false)
const visibleSections = computed(() => sections.filter(section => allowed(section.permission)))
const panels = [
  { label: 'salesOverview', permission: 'reports.sales.read', path: '/reports', icon: Activity },
  { label: 'inventory', permission: 'inventory.read', path: '/inventory', icon: Boxes },
] as const
const activityPanels = computed(() => panels.filter(panel => allowed(panel.permission)))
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

    <section v-if="visibleSections.length" class="surface dashboard-panel" aria-labelledby="quick-actions">
      <h2 id="quick-actions" class="panel-heading"><LayoutGrid :size="19" aria-hidden="true" />{{ t('quickActions') }}</h2>
      <ul class="quick-grid">
        <li v-for="section in visibleSections" :key="section.path">
          <RouterLink :to="section.path" class="quick-link">
            <span class="module-icon"><component :is="section.icon" :size="20" aria-hidden="true" /></span>
            <span>{{ t(section.title) }}</span>
            <MoveUpLeft class="quick-arrow ltr:-scale-x-100" :size="15" aria-hidden="true" />
          </RouterLink>
        </li>
      </ul>
    </section>

    <section v-if="activityPanels.length" class="activity-grid" :aria-label="t('moduleStatus')">
      <article v-for="panel in activityPanels" :key="panel.label" class="surface dashboard-panel">
        <h2 class="panel-heading"><component :is="panel.icon" :size="19" aria-hidden="true" />{{ t(panel.label) }}</h2>
        <div class="activity-empty">
          <component :is="panel.icon" :size="35" :stroke-width="1.5" aria-hidden="true" />
          <RouterLink :to="panel.path" class="ui-button px-4">{{ t(panel.label) }}</RouterLink>
        </div>
      </article>
    </section>
  </div>
</template>
