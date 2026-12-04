<script setup lang="ts">
import type { Component } from 'vue'

defineProps<{ title: string; icon: Component }>()
</script>

<template>
  <section class="rounded-2xl border border-mk-line bg-white p-6 md:p-9">
    <span class="mb-5 grid size-12 place-items-center rounded-xl bg-mk-bg text-mk-brown">
      <component :is="icon" :size="25" aria-hidden="true" />
    </span>
    <h1 class="text-3xl font-black">{{ title }}</h1>
    <p class="mt-3 text-mk-muted">هذا القسم لم يُنفّذ بعد.</p>
    <RouterLink to="/" class="mt-6 inline-flex min-h-11 items-center rounded-lg bg-mk-brown px-4 font-bold text-white hover:bg-mk-light-brown">
      العودة إلى الرئيسية
    </RouterLink>
  </section>
</template>
