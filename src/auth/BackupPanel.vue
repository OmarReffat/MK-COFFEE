<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import { backupAction } from './backup'
import type { BackupHistory, BackupManifest } from './backup'
import { t } from '../localization'
import type { MessageKey } from '../localization'

const props = defineProps<{ canCreate: boolean; canRestore: boolean }>()
const emit = defineEmits<{ restored: [] }>()
const busy = ref(false)
const message = ref<MessageKey | null>(null)
const failed = ref(false)
const entries = ref<BackupHistory[]>([])
const selection = ref<{ token: string; manifest: BackupManifest } | null>(null)
const codes = new Map<unknown, MessageKey>([
  ['invalid_container', 'invalidBackup'], ['invalid_snapshot', 'invalidBackup'],
  ['checksum_mismatch', 'invalidBackup'], ['incompatible_version', 'backupIncompatible'],
  ['size_limit', 'backupTooLarge'], ['missing_owner', 'backupMissingOwner'],
  ['recovery_required', 'backupRecovery'], ['locked', 'locked'], ['forbidden', 'forbidden'],
])

async function loadHistory() {
  const result = await backupAction({ type: 'history' })
  if (result.state === 'history') entries.value = result.entries
}

async function run(action: () => Promise<void>) {
  if (busy.value) return
  busy.value = true
  message.value = null
  try {
    await action()
    failed.value = false
  } catch (error) {
    failed.value = true
    message.value = codes.get(error) ?? 'databaseUnavailable'
  } finally {
    busy.value = false
  }
}

function create() {
  void run(async () => {
    const result = await backupAction({ type: 'create' })
    if (result.state === 'created') {
      await loadHistory()
      message.value = 'backupCreated'
    }
  })
}

function inspect() {
  void run(async () => {
    const result = await backupAction({ type: 'inspect' })
    if (result.state === 'selected') selection.value = result
  })
}

function restore() {
  const token = selection.value?.token
  if (!token) return
  selection.value = null
  void run(async () => {
    const result = await backupAction({ type: 'restore', token })
    if (result.state === 'restored') emit('restored')
  })
}

function cancel() {
  selection.value = null
  void run(async () => { await backupAction({ type: 'cancel' }) })
}

onMounted(() => {
  if (props.canCreate) void run(loadHistory)
})
onUnmounted(() => {
  if (selection.value) void backupAction({ type: 'cancel' }).catch(() => {})
})
</script>

<template>
  <section class="grid gap-4 rounded-xl border border-mk-line bg-white p-4" :aria-busy="busy">
    <h2 class="text-xl font-bold">{{ t('backups') }}</h2>
    <p class="rounded-lg bg-mk-bg p-3 text-sm">{{ t('backupWarning') }}</p>
    <p v-if="message" :role="failed ? 'alert' : 'status'" class="rounded-lg bg-mk-bg p-3">{{ t(message) }}</p>
    <p v-if="busy" role="status">{{ t('working') }}</p>
    <div class="flex flex-wrap gap-2">
      <button v-if="canCreate" type="button" :disabled="busy || !!selection" class="min-h-11 rounded-lg bg-mk-brown px-3 text-white" @click="create">{{ t('createBackup') }}</button>
      <button v-if="canRestore" type="button" :disabled="busy || !!selection" class="min-h-11 rounded-lg border border-mk-line px-3" @click="inspect">{{ t('selectBackup') }}</button>
    </div>
    <section v-if="selection" class="grid gap-3 rounded-lg border border-mk-red p-3">
      <h3 class="font-bold">{{ t('backupFile') }}</h3>
      <dl class="grid gap-1 text-sm">
        <div>{{ t('backupDate') }} <bdi>{{ selection.manifest.createdAt }}</bdi></div>
        <div>{{ t('backupSize') }} <bdi>{{ selection.manifest.databaseBytes }}</bdi></div>
        <div>{{ t('schemaVersion') }} <bdi>{{ selection.manifest.schemaVersion }}</bdi></div>
      </dl>
      <p>{{ t('confirmBackup') }}</p>
      <div class="flex flex-wrap gap-2">
        <button type="button" :disabled="busy" class="min-h-11 rounded-lg bg-mk-red px-3 text-white" @click="restore">{{ t('replaceBackup') }}</button>
        <button type="button" :disabled="busy" class="min-h-11 rounded-lg border px-3" @click="cancel">{{ t('dismiss') }}</button>
      </div>
    </section>
    <div v-if="canCreate" class="grid gap-2">
      <h3 class="font-bold">{{ t('backupHistory') }}</h3>
      <p v-if="!entries.length" class="text-sm">{{ t('noBackups') }}</p>
      <ul v-else class="divide-y divide-mk-line">
        <li v-for="entry in entries" :key="entry.id" class="flex flex-wrap justify-between gap-2 py-2 text-sm">
          <bdi>{{ entry.createdAt }}</bdi><span>{{ t('backupSize') }} <bdi>{{ entry.sizeBytes }}</bdi></span>
        </li>
      </ul>
    </div>
  </section>
</template>
