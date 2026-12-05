<script setup lang="ts">
import AppShell from './components/AppShell.vue'
import { t } from './localization'
import { errorMessages, useErrorStore } from './stores/errors'

const errors = useErrorStore()
</script>

<template>
  <AppShell>
    <div v-if="errors.current" class="mb-5 flex flex-wrap items-center gap-3 rounded-xl border border-mk-red bg-white p-4 text-mk-red">
      <p role="alert">{{ t(errorMessages[errors.current.code]) }}</p>
      <button type="button" class="rounded-lg border min-h-11 px-3" @click="errors.dismiss">{{ t('dismiss') }}</button>
    </div>
    <RouterView />
  </AppShell>
</template>
