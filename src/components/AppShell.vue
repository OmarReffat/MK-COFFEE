<script setup lang="ts">
import { Coffee, Menu, PanelRightClose, PanelRightOpen, X } from '@lucide/vue'
import { computed, inject, nextTick, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { canAccess } from '../auth/permissions'
import { t } from '../localization'
import { home, sections } from '../router/sections'

const allowed = inject(canAccess, () => false)
const navigation = computed(() => [home, ...sections.filter(item => allowed(item.permission))])
const menuOpen = ref(false)
const sidebarCollapsed = ref(false)
const content = ref<HTMLElement | null>(null)
const nav = ref<HTMLElement | null>(null)
const menuButton = ref<HTMLButtonElement | null>(null)
const route = useRoute()

async function toggleMenu() {
  menuOpen.value = !menuOpen.value
  if (menuOpen.value) {
    await nextTick()
    const current = nav.value?.querySelector<HTMLElement>('[aria-current="page"]')
    const target = current ?? nav.value?.querySelector<HTMLElement>('a')
    target?.focus()
  }
}

function closeMenu() {
  if (!menuOpen.value) return
  menuOpen.value = false
  menuButton.value?.focus()
}

function focusContent() {
  menuOpen.value = false
  content.value?.focus({ preventScroll: true })
}

watch(() => route.path, focusContent, { flush: 'post' })
</script>

<template>
  <a
    class="sr-only focus:not-sr-only focus:fixed focus:z-10 focus:rounded-lg focus:bg-white focus:p-3"
    href="#main-content"
    @click.prevent="focusContent"
  >{{ t('skip') }}</a>
  <div class="app-layout viewport-insets min-h-dvh" :class="{ 'sidebar-collapsed': sidebarCollapsed }">
    <header class="shell-rail bg-mk-dark text-white" @keydown.esc="closeMenu">
      <div class="rail-heading flex items-center justify-between gap-2 p-4">
        <RouterLink to="/" class="flex items-center gap-3" :aria-label="'MK COFFEE — ' + t('home')" @click="route.path === '/' && focusContent()">
          <span class="grid size-11 shrink-0 place-items-center rounded-xl bg-mk-gold text-mk-dark">
            <Coffee :size="23" aria-hidden="true" />
          </span>
          <span class="rail-label text-lg font-black tracking-wide" dir="ltr">MK COFFEE</span>
        </RouterLink>
        <button
          type="button"
          class="desktop-toggle size-11 shrink-0 place-items-center rounded-lg hover:bg-white/15"
          aria-controls="app-navigation"
          :aria-expanded="!sidebarCollapsed"
          :aria-label="t(sidebarCollapsed ? 'expand' : 'collapse')"
          @click="sidebarCollapsed = !sidebarCollapsed"
        >
          <component :is="sidebarCollapsed ? PanelRightOpen : PanelRightClose" class="ltr:-scale-x-100" :size="22" aria-hidden="true" />
        </button>
        <button
          ref="menuButton"
          type="button"
          class="grid size-11 place-items-center rounded-lg border border-white/30 md:hidden"
          aria-controls="app-navigation"
          :aria-expanded="menuOpen"
          :aria-label="t('menu')"
          @click="toggleMenu"
        >
          <component :is="menuOpen ? X : Menu" :size="22" aria-hidden="true" />
        </button>
      </div>
      <nav
        id="app-navigation"
        ref="nav"
        :aria-label="t('navigation')"
        class="app-navigation grid grid-cols-2 gap-1.5 px-3 pb-4 md:grid-cols-1"
        :class="{ 'menu-closed': !menuOpen }"
      >
        <RouterLink
          v-for="item in navigation"
          :key="item.path"
          :to="item.path"
          :aria-label="t(item.title)"
          :title="t(item.title)"
          exact-active-class="is-current"
          class="nav-link flex min-h-11 items-center gap-2.5 rounded-lg px-3 py-2 text-sm font-bold hover:bg-white/15"
          @click="route.path === item.path && focusContent()"
        >
          <component :is="item.icon" :size="19" class="shrink-0" aria-hidden="true" />
          <span class="rail-label">{{ t(item.title) }}</span>
        </RouterLink>
      </nav>
    </header>
    <main id="main-content" ref="content" tabindex="-1" class="min-w-0 px-5 py-7 md:px-10 md:py-10">
      <div class="mx-auto w-full" :class="{ 'max-w-5xl': route.meta.width !== 'full' }">
        <slot />
      </div>
    </main>
  </div>
</template>
