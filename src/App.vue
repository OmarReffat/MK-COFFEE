<script setup lang="ts">
import AppShell from './components/AppShell.vue'
import { useErrorStore } from './stores/errors'

const errors = useErrorStore()
</script>

<template>
  <AppShell>
    <div v-if="errors.message" class="mb-5 flex flex-wrap items-center gap-3 rounded-xl border border-mk-red bg-white p-4 text-mk-red">
      <p role="alert">{{ errors.message }}</p>
      <button type="button" class="rounded-lg border px-3 py-1" @click="errors.dismiss">إغلاق</button>
    </div>
    <RouterView />
  </AppShell>
</template>
