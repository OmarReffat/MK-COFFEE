<script setup lang="ts">
import { ChevronDown, Coffee, Ellipsis, PanelRightClose, PanelRightOpen, UserRound } from '@lucide/vue'
import { computed, inject, nextTick, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { canAccess } from '../auth/permissions'
import { t } from '../localization'
import { home, sections } from '../router/sections'
import AppearanceControls from './AppearanceControls.vue'
import GlobalSearch from './GlobalSearch.vue'

defineProps<{ displayName: string }>()
const allowed = inject(canAccess, () => false)
const navigation = computed(() => [home, ...sections.filter(item => allowed(item.permission))])
const primaryPaths = new Set(['/', '/pos', '/tables', '/products'])
const primary = computed(() => navigation.value.filter(item => primaryPaths.has(item.path)))
const secondary = computed(() => navigation.value.filter(item => !primaryPaths.has(item.path)))
const menuOpen = ref(false)
const sidebarCollapsed = ref(false)
const content = ref<HTMLElement | null>(null)
const nav = ref<HTMLElement | null>(null)
const menuButton = ref<HTMLButtonElement | null>(null)
const profile = ref<HTMLDetailsElement | null>(null)
const route = useRoute()

async function toggleMenu() {
  if (menuOpen.value) return closeMenu()
  menuOpen.value = true
  await nextTick()
  const target = nav.value?.querySelector<HTMLElement>('[aria-current="page"]') ?? nav.value?.querySelector<HTMLElement>('a')
  target?.focus()
}

function closeMenu() {
  if (!menuOpen.value) return
  menuOpen.value = false
  menuButton.value?.focus()
}

function closeProfile() {
  if (!profile.value?.open) return
  profile.value.open = false
  profile.value.querySelector('summary')?.focus()
}

function focusContent() {
  menuOpen.value = false
  content.value?.focus({ preventScroll: true })
}

watch(() => route.path, focusContent, { flush: 'post' })
</script>

<template>
  <a class="skip-link sr-only focus:not-sr-only" href="#main-content" @click.prevent="focusContent">{{ t('skip') }}</a>
  <div class="app-layout viewport-insets min-h-dvh" :class="{ 'sidebar-collapsed': sidebarCollapsed }" @keydown.esc="closeMenu">
    <aside class="shell-rail hidden md:flex">
      <div class="rail-heading">
        <RouterLink to="/" class="brand-link" :aria-label="'MK COFFEE — ' + t('home')" @click="route.path === '/' && focusContent()">
          <span class="brand-mark"><Coffee :size="24" aria-hidden="true" /></span>
          <span class="rail-label leading-tight"><b dir="ltr">MK COFFEE</b><small>{{ t('cafeManagement') }}</small></span>
        </RouterLink>
        <button type="button" class="desktop-toggle rail-toggle" aria-controls="app-navigation" :aria-expanded="!sidebarCollapsed"
          :aria-label="t(sidebarCollapsed ? 'expand' : 'collapse')" @click="sidebarCollapsed = !sidebarCollapsed">
          <component :is="sidebarCollapsed ? PanelRightOpen : PanelRightClose" class="ltr:-scale-x-100" :size="18" aria-hidden="true" />
        </button>
      </div>
      <nav id="app-navigation" :aria-label="t('navigation')" class="grid gap-1 px-2.5">
        <RouterLink v-for="item in navigation" :key="item.path" :to="item.path" :aria-label="t(item.title)" :title="t(item.title)" exact-active-class="is-current"
          class="nav-link rail-link" @click="route.path === item.path && focusContent()">
          <component :is="item.icon" :size="19" aria-hidden="true" /><span class="rail-label">{{ t(item.title) }}</span>
        </RouterLink>
      </nav>
    </aside>

    <div class="min-w-0">
      <header class="shell-header">
        <RouterLink to="/" class="brand-link mobile-brand" :aria-label="t('home')">
          <span class="brand-mark"><Coffee :size="19" aria-hidden="true" /></span>
          <b dir="ltr" class="hidden min-[360px]:inline">MK COFFEE</b>
        </RouterLink>
        <span class="hidden truncate font-bold text-mk-muted md:block">{{ t('workspace') }} <span aria-hidden="true">/</span> {{ t(route.meta.title ?? 'home') }}</span>
        <div class="flex min-w-0 items-center gap-2">
          <GlobalSearch />
          <AppearanceControls />
          <details ref="profile" class="profile relative min-w-0" @keydown.esc.stop="closeProfile">
            <summary class="ui-button min-w-11 gap-2 px-2" :aria-label="t('profile')" :title="displayName">
              <span class="profile-icon"><UserRound :size="16" aria-hidden="true" /></span>
              <bdi class="hidden max-w-36 truncate text-sm font-bold sm:block">{{ displayName }}</bdi>
              <ChevronDown class="hidden sm:block" :size="14" aria-hidden="true" />
            </summary>
            <div class="profile-menu surface">
              <bdi class="block break-words px-3 pb-2 font-bold">{{ displayName }}</bdi>
              <slot name="account" :close="closeProfile" />
            </div>
          </details>
        </div>
      </header>
      <main id="main-content" ref="content" tabindex="-1" class="workspace-content min-w-0">
        <div class="mx-auto w-full" :class="{ 'max-w-5xl': route.meta.width !== 'full' && route.path !== '/' }"><slot /></div>
      </main>
    </div>

    <div class="mobile-dock md:hidden">
      <nav v-if="menuOpen" id="secondary-navigation" ref="nav" :aria-label="t('menu')" class="mobile-more surface">
        <RouterLink v-for="item in secondary" :key="item.path" :to="item.path" exact-active-class="is-current" class="nav-link rail-link"
          @click="route.path === item.path && focusContent()">
          <component :is="item.icon" :size="19" aria-hidden="true" />{{ t(item.title) }}
        </RouterLink>
      </nav>
      <nav :aria-label="t('navigation')" class="mobile-primary">
        <RouterLink v-for="item in primary" :key="item.path" :to="item.path" exact-active-class="is-current" class="nav-link dock-link"
          @click="route.path === item.path && focusContent()">
          <component :is="item.icon" :size="20" aria-hidden="true" /><span>{{ t(item.title) }}</span>
        </RouterLink>
        <button v-if="secondary.length" ref="menuButton" type="button" class="nav-link dock-link" :class="{ 'is-current': secondary.some(item => item.path === route.path) }"
          :aria-controls="menuOpen ? 'secondary-navigation' : undefined" :aria-expanded="menuOpen" @click="toggleMenu">
          <Ellipsis :size="21" aria-hidden="true" />{{ t('more') }}
        </button>
      </nav>
    </div>
  </div>
</template>
