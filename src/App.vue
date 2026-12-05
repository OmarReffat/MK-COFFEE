<script setup lang="ts">
import { inject, onMounted, onUnmounted, provide, ref } from 'vue'
import { useRouter } from 'vue-router'
import AppShell from './components/AppShell.vue'
import { canAccess } from './auth/permissions'
import BackupPanel from './auth/BackupPanel.vue'
import LegacyPanel from './auth/LegacyPanel.vue'
import AuthForm from './auth/AuthForm.vue'
import { authTransport, nativeAuth } from './auth/transport'
import type { Request, Status } from './auth/transport'
import { t } from './localization'
import type { MessageKey } from './localization'
import { errorMessages, useErrorStore } from './stores/errors'

const errors = useErrorStore()
const router = useRouter()
const dispatch = inject(authTransport, nativeAuth)
const status = ref<Status | null>(null)
const processing = ref(false)
const changing = ref(false)
const authError = ref<MessageKey | null>(null)
const messages = new Map<unknown, MessageKey>([
  ['database_unavailable', 'databaseUnavailable'], ['invalid_profile', 'invalidProfile'],
  ['password_policy', 'passwordPolicy'], ['password_mismatch', 'passwordMismatch'],
  ['setup_closed', 'setupClosed'], ['invalid_credentials', 'invalidCredentials'],
  ['try_later', 'tryLater'], ['locked', 'locked'],
])
let sequence = 0
let lastActivity = 0
function allowed(permission?: string) {
  return !permission || (status.value?.state === 'authenticated' && status.value.permissions.includes(permission))
}
provide(canAccess, allowed)
const removeGuard = router.beforeEach((target) => status.value?.state === 'authenticated' && !allowed(target.meta.permission) ? '/' : true)
let timer: ReturnType<typeof setInterval> | undefined

async function request(action: Request) {
  const passive = action.type === 'status' || action.type === 'activity'
  if (passive && processing.value) return
  const order = ++sequence
  if (!passive) {
    processing.value = true
    authError.value = null
  }
  try {
    const next = await dispatch(action)
    if (order !== sequence) return
    status.value = next
    if (next.state === 'authenticated' && !allowed(router.currentRoute.value.meta.permission)) {
      await router.replace('/')
    }
    if (next.state !== 'authenticated') {
      changing.value = false
      errors.dismiss()
      if (router.currentRoute.value.path !== '/') await router.replace('/')
    }
  } catch (error) {
    if (order !== sequence) return
    authError.value = messages.get(error) ?? 'databaseUnavailable'
    if (passive || action.type === 'lock' || action.type === 'logout') {
      status.value = null
      changing.value = false
    }
  } finally {
    if (order === sequence) processing.value = false
  }
}

function activity(event: Event) {
  const now = Date.now()
  if (event.isTrusted && status.value?.state === 'authenticated' && now - lastActivity >= 10_000) {
    lastActivity = now
    void request({ type: 'activity' })
  }
}

function onResume() {
  if (document.visibilityState === 'visible' && status.value?.state === 'authenticated') {
    void request({ type: 'status' })
  }
}

onMounted(() => {
  void request({ type: 'status' })
  timer = setInterval(() => {
    if (status.value?.state === 'authenticated') void request({ type: 'status' })
  }, 5000)
  window.addEventListener('pointerdown', activity)
  window.addEventListener('keydown', activity)
  window.addEventListener('focus', onResume)
  document.addEventListener('visibilitychange', onResume)
})

onUnmounted(() => {
  removeGuard()
  clearInterval(timer)
  window.removeEventListener('pointerdown', activity)
  window.removeEventListener('keydown', activity)
  window.removeEventListener('focus', onResume)
  document.removeEventListener('visibilitychange', onResume)
})
</script>

<template>
  <AppShell v-if="status?.state === 'authenticated'">
    <div class="mb-4 flex flex-wrap items-center gap-2">
      <span class="font-bold">{{ status.user.displayName }}</span>
      <button type="button" class="min-h-11 rounded-lg border border-mk-line bg-white px-3" @click="changing = !changing; authError = null">{{ t('changePassword') }}</button>
      <button type="button" class="min-h-11 rounded-lg border border-mk-line bg-white px-3" :disabled="processing" @click="request({ type: 'lock' })">{{ t('lock') }}</button>
      <button type="button" class="min-h-11 rounded-lg border border-mk-line bg-white px-3" :disabled="processing" @click="request({ type: 'logout' })">{{ t('logout') }}</button>
    </div>
    <div v-if="errors.current" class="mb-5 flex flex-wrap items-center gap-3 rounded-xl border border-mk-red bg-white p-4 text-mk-red">
      <p role="alert">{{ t(errorMessages[errors.current.code]) }}</p>
      <button type="button" class="min-h-11 rounded-lg border px-3" @click="errors.dismiss">{{ t('dismiss') }}</button>
    </div>
    <AuthForm v-if="changing" mode="change" :busy="processing" :error="authError" @submit="request" />
    <template v-else>
      <RouterView />
      <BackupPanel
        v-if="router.currentRoute.value.path === '/settings' && (allowed('backup.create') || allowed('backup.restore'))"
        class="mt-5" :can-create="allowed('backup.create')" :can-restore="allowed('backup.restore')"
        @restored="request({ type: 'status' })"
      />
      <LegacyPanel v-if="router.currentRoute.value.path === '/settings' && allowed('legacy.import')" class="mt-5" />
    </template>
  </AppShell>
  <main v-else class="auth-layout viewport-insets min-h-dvh">
    <section class="mx-auto my-auto grid w-full max-w-md gap-4 rounded-2xl border border-mk-line bg-white p-4 sm:p-6">
      <span dir="ltr" class="w-fit font-black text-mk-brown">MK COFFEE</span>
      <AuthForm v-if="status" :key="status.state" :mode="status.state" :busy="processing" :error="authError" @submit="request" />
      <details v-if="status?.state === 'setup'">
        <summary class="min-h-11 cursor-pointer rounded-lg border border-mk-line px-3 py-2 font-bold">{{ t('backups') }}</summary>
        <BackupPanel class="mt-2" :can-create="false" :can-restore="true" @restored="request({ type: 'status' })" />
      </details>
      <template v-if="!status && authError">
        <p role="alert">{{ t(authError) }}</p>
        <button type="button" class="min-h-11 rounded-lg border px-3" @click="request({ type: 'status' })">{{ t('retry') }}</button>
      </template>
      <p v-else-if="!status" role="status">{{ t('working') }}</p>
    </section>
  </main>
</template>
