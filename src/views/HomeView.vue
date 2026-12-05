<script setup lang="ts">
import { computed, inject } from 'vue'
import { canAccess } from '../auth/permissions'
import { t } from '../localization'
import { sections } from '../router/sections'

const allowed = inject(canAccess, () => false)
const visibleSections = computed(() => sections.filter(section => allowed(section.permission)))
</script>

<template>
  <section class="mb-7 rounded-2xl bg-mk-brown px-6 py-8 text-white md:px-9">
    <h1 class="text-3xl font-black">{{ t('home') }}</h1>
    <p class="mt-2 text-white/90">{{ t('chooseSection') }}</p>
  </section>
  <ul class="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
    <li v-for="section in visibleSections" :key="section.path">
      <RouterLink
        :to="section.path"
        class="flex min-h-20 items-center gap-4 rounded-xl border border-mk-line bg-white px-4 py-3 font-bold hover:border-mk-brown"
      >
        <span class="grid size-10 shrink-0 place-items-center rounded-lg bg-mk-bg text-mk-brown">
          <component :is="section.icon" :size="21" aria-hidden="true" />
        </span>
        {{ t(section.title) }}
      </RouterLink>
    </li>
  </ul>
</template>
