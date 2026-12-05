<script setup lang="ts">
import { invoke } from '@tauri-apps/api/core'
import { onUnmounted, ref } from 'vue'
import { t } from '../localization'
import type { MessageKey } from '../localization'

type Preview = { drinks: number; beans: number; invoices: number; expenses: number; openTables: number; duplicates: number }
type Outcome = { inserted: number; duplicates: number }
type Response = { state: 'cancelled' } | { state: 'selected'; token: string; preview: Preview } | { state: 'imported'; result: Outcome }

const fields: Array<[keyof Preview, MessageKey]> = [
  ['drinks', 'legacyDrinks'], ['beans', 'legacyBeans'], ['invoices', 'legacyInvoices'],
  ['expenses', 'expenses'], ['openTables', 'legacyOpenTables'], ['duplicates', 'legacyDuplicates'],
]
const errors = new Map<unknown, MessageKey>([
  ['invalid_legacy', 'legacyInvalid'], ['legacy_precision', 'legacyPrecision'],
  ['legacy_conflict', 'legacyConflict'], ['legacy_too_large', 'backupTooLarge'],
  ['recovery_backup_failed', 'legacyRecoveryFailed'], ['forbidden', 'forbidden'], ['locked', 'locked'],
])
const pending = ref<{ token: string; preview: Preview } | null>(null)
const result = ref<Outcome | null>(null)
const error = ref<MessageKey | null>(null)
const busy = ref(false)

async function request(type: 'inspect' | 'import' | 'cancel') {
  if (busy.value) return
  const token = pending.value?.token
  if (type === 'import' && !token) return
  busy.value = true
  error.value = null
  result.value = null
  pending.value = null
  try {
    const response = await invoke<Response>('legacy_action', { request: type === 'import' ? { type, token } : { type } })
    if (response.state === 'selected') pending.value = response
    if (response.state === 'imported') result.value = response.result
  } catch (cause) {
    error.value = errors.get(cause) ?? 'databaseUnavailable'
  } finally {
    busy.value = false
  }
}

onUnmounted(() => {
  if (pending.value) void invoke('legacy_action', { request: { type: 'cancel' } }).catch(() => {})
})
</script>

<template>
  <section class="grid gap-4 rounded-xl border border-mk-line bg-white p-4" :aria-busy="busy">
    <h2 class="text-xl font-bold">{{ t('legacyImport') }}</h2>
    <p class="text-sm text-mk-muted">{{ t('legacyExplanation') }}</p>
    <p v-if="error" role="alert" class="text-mk-red">{{ t(error) }}</p>
    <p v-if="busy" role="status">{{ t('working') }}</p>
    <button v-if="!pending" type="button" :disabled="busy" class="min-h-11 w-fit rounded-lg border px-3" @click="request('inspect')">{{ t('legacySelect') }}</button>
    <template v-else>
      <dl class="grid gap-2 rounded-lg bg-mk-bg p-3 sm:grid-cols-2">
        <div v-for="[key, label] in fields" :key="key" class="flex justify-between gap-2"><dt>{{ t(label) }}</dt><dd>{{ pending.preview[key] }}</dd></div>
      </dl>
      <div class="flex flex-wrap gap-2">
        <button type="button" class="min-h-11 rounded-lg bg-mk-brown px-3 text-white" @click="request('import')">{{ t('legacyConfirm') }}</button>
        <button type="button" class="min-h-11 rounded-lg border px-3" @click="request('cancel')">{{ t('dismiss') }}</button>
      </div>
    </template>
    <p v-if="result" role="status">{{ t('legacyImported') }} {{ result.inserted }} · {{ t('legacyDuplicates') }} {{ result.duplicates }}</p>
  </section>
</template>
