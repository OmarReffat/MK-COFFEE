<script setup lang="ts">
import { Coffee, Menu } from '@lucide/vue'
import { ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { home, sections } from '../router/sections'

const navigation = [home, ...sections]
const menuOpen = ref(false)
const content = ref<HTMLElement | null>(null)
const route = useRoute()

watch(() => route.path, () => {
  menuOpen.value = false
  content.value?.focus()
})
</script>

<template>
  <a class="sr-only focus:not-sr-only" href="#main-content" @click.prevent="content?.focus()">انتقل إلى المحتوى</a>
  <div class="app-layout min-h-dvh md:grid md:grid-cols-[16rem_minmax(0,1fr)]">
    <header class="bg-mk-dark text-white md:sticky md:top-0 md:h-dvh md:overflow-y-auto">
      <div class="flex items-center justify-between gap-3 px-5 py-5 md:justify-start md:px-6 md:py-7">
        <RouterLink to="/" class="flex items-center gap-3" aria-label="MK COFFEE — الرئيسية" @click="menuOpen = false">
          <span class="grid size-11 place-items-center rounded-xl bg-mk-gold text-mk-dark">
            <Coffee :size="23" aria-hidden="true" />
          </span>
          <span class="text-lg font-black tracking-wide" dir="ltr">MK COFFEE</span>
        </RouterLink>
        <button
          type="button"
          class="grid size-11 place-items-center rounded-lg border border-white/30 md:hidden"
          aria-controls="app-navigation"
          :aria-expanded="menuOpen"
          aria-label="قائمة التنقل"
          @click="menuOpen = !menuOpen"
        >
          <Menu :size="22" aria-hidden="true" />
        </button>
      </div>
      <nav
        id="app-navigation"
        aria-label="التنقل الرئيسي"
        class="app-navigation grid grid-cols-2 gap-1.5 px-3 pb-4 md:grid md:grid-cols-1 md:px-4"
        :class="{ 'is-collapsed': !menuOpen }"
      >
        <RouterLink
          v-for="item in navigation"
          :key="item.path"
          :to="item.path"
          exact-active-class="is-current"
          class="nav-link flex min-h-11 items-center gap-2.5 rounded-lg px-3 py-2 text-sm font-bold hover:bg-white/15"
          @click="menuOpen = false"
        >
          <component :is="item.icon" :size="19" class="shrink-0" aria-hidden="true" />
          {{ item.title }}
        </RouterLink>
      </nav>
    </header>
    <main id="main-content" ref="content" tabindex="-1" class="min-w-0 px-5 py-7 md:px-10 md:py-10">
      <div class="mx-auto max-w-5xl">
        <slot />
      </div>
    </main>
  </div>
</template>
