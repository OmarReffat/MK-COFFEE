<script setup lang="ts">
import { invoke } from '@tauri-apps/api/core'
import { Coffee, KeyRound, LockKeyhole, LogOut, Settings } from '@lucide/vue'
import AppearanceControls from './components/AppearanceControls.vue'
import { inject, onMounted, onUnmounted, provide, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import AppShell from './components/AppShell.vue'
import { canAccess } from './auth/permissions'
import BackupPanel from './auth/BackupPanel.vue'
import LegacyPanel from './auth/LegacyPanel.vue'
import DemoPanel from './auth/DemoPanel.vue'
import AuthForm from './auth/AuthForm.vue'
import { accountRequest, authTransport, nativeAuth } from './auth/transport'
import type { Request, Status } from './auth/transport'
import { t } from './localization'
import type { MessageKey } from './localization'
import { errorMessages, useErrorStore } from './stores/errors'

const errors = useErrorStore()
const router = useRouter()
const dispatch = inject(authTransport, nativeAuth)
const status = ref<Status | null>(null)
const processing = ref(false)
const demo = ref(false)
let returnTo = '/'
const roleNames = new Map<string, MessageKey>([['owner', 'owner'], ['manager', 'manager'], ['cashier', 'cashier'], ['inventory_clerk', 'inventoryClerk']])
const authError = ref<MessageKey | null>(null)
const messages = new Map<unknown, MessageKey>([
  ['database_unavailable', 'databaseUnavailable'], ['database_newer', 'databaseNewer'], ['database_incompatible', 'databaseIncompatible'], ['invalid_profile', 'invalidProfile'],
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
    const before = status.value
    if (next.state === 'screen_locked' && before?.state === 'authenticated') {
      returnTo = router.currentRoute.value.fullPath
    }
    status.value = next
    if (next.state === 'authenticated' && action.type === 'unlock') {
      const target = router.resolve(returnTo)
      returnTo = '/'
      await router.replace(allowed(target.meta.permission) ? target.fullPath : '/')
    } else if (next.state === 'authenticated' && !allowed(router.currentRoute.value.meta.permission)) {
      await router.replace('/')
    } else if (next.state !== 'authenticated') {
      errors.dismiss()
      if (next.state !== 'screen_locked') returnTo = '/'
      if (router.currentRoute.value.path !== '/') await router.replace('/')
    }
  } catch (error) {
    if (order !== sequence) return
    authError.value = messages.get(error) ?? 'databaseUnavailable'
    if (passive || action.type === 'lock' || action.type === 'logout') {
      status.value = null
    }
  } finally {
    if (order === sequence) processing.value = false
  }
}

provide(accountRequest, { submit: request, processing, error: authError })
watch(() => router.currentRoute.value.path, () => { if (status.value?.state === 'authenticated') authError.value = null })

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

async function changeProfile(value: boolean) {
  demo.value = value
  status.value = null
  returnTo = '/'
  errors.dismiss()
  await router.replace('/')
  await request({ type: 'status' })
}

onMounted(() => {
  void invoke<boolean>('demo_status').then(value => { demo.value = value }).catch(() => {})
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
  <AppShell v-if="status?.state === 'authenticated'" :display-name="status.user.displayName" :key="String(demo)">
    <template #account="{ close }">
      <RouterLink class="account-action" to="/account/password" @click="close"><KeyRound :size="17" aria-hidden="true" />{{ t('changePassword') }}</RouterLink>
      <RouterLink v-if="allowed('settings.manage')" class="account-action" to="/settings" @click="close"><Settings :size="17" aria-hidden="true" />{{ t('accountSettings') }}</RouterLink>
      <button type="button" class="account-action" :disabled="processing" @click="close(); request({ type: 'lock' })"><LockKeyhole :size="17" aria-hidden="true" />{{ t('lock') }}</button>
      <button type="button" class="account-action" :disabled="processing" @click="close(); request({ type: 'logout' })"><LogOut :size="17" aria-hidden="true" />{{ t('logout') }}</button>
    </template>
    <p v-if="demo" class="pos-total mb-3" role="status">{{ t('demoMode') }}</p>
    <div v-if="errors.current" class="mb-5 flex flex-wrap items-center gap-3 surface border-mk-red p-4 text-mk-red">
      <p role="alert">{{ t(errorMessages[errors.current.code]) }}</p>
      <button type="button" class="ui-button px-3" @click="errors.dismiss">{{ t('dismiss') }}</button>
    </div>
    <RouterView :key="['/pos', '/invoices', '/inventory', '/purchases', '/expenses'].includes(router.currentRoute.value.path) ? router.currentRoute.value.fullPath : router.currentRoute.value.path" />
      <BackupPanel
        v-if="!demo && router.currentRoute.value.path === '/settings' && (allowed('backup.create') || allowed('backup.restore'))"
        class="mt-5" :can-create="allowed('backup.create')" :can-restore="allowed('backup.restore')"
        @restored="request({ type: 'status' })"
      />
      <LegacyPanel v-if="!demo && router.currentRoute.value.path === '/settings' && allowed('legacy.import')" class="mt-5" />
    <DemoPanel v-if="router.currentRoute.value.path === '/settings' && allowed('demo.manage')" :demo="demo" class="mt-5" @changed="changeProfile" />
  </AppShell>
  <main v-else class="auth-layout viewport-insets min-h-dvh">
    <section class="surface mx-auto my-auto grid w-full max-w-lg gap-4 p-4 sm:p-6">
      <div class="flex items-center justify-between gap-2">
        <span class="brand-link"><span class="brand-mark"><Coffee :size="20" aria-hidden="true" /></span><b dir="ltr">MK COFFEE</b></span>
        <AppearanceControls />
      </div>
      <p v-if="demo" class="pos-total">{{ t('demoMode') }}</p>
      <div v-if="status?.state === 'screen_locked'" class="grid gap-1 rounded-lg bg-mk-bg p-3">
        <strong><bdi>{{ status.user.displayName }}</bdi></strong>
        <small>{{ status.roles.map(role => t(roleNames.get(role) ?? 'roles')).join(' · ') }}</small>
      </div>
      <AuthForm v-if="status" :key="status.state" :mode="status.state" :busy="processing" :error="authError" @submit="request" />
      <button v-if="status?.state === 'screen_locked'" type="button" class="ui-button px-3" :disabled="processing" @click="request({ type: 'logout' })">{{ t('switchAccount') }}</button>
      <details v-if="!demo && status?.state === 'setup'">
        <summary class="min-h-11 cursor-pointer rounded-lg border border-mk-line px-3 py-2 font-bold">{{ t('backups') }}</summary>
        <BackupPanel class="mt-2" :can-create="false" :can-restore="true" @restored="request({ type: 'status' })" />
      </details>
      <template v-if="!status && authError">
        <p role="alert">{{ t(authError) }}</p>
        <button type="button" class="ui-button px-3" @click="request({ type: 'status' })">{{ t('retry') }}</button>
      </template>
      <p v-else-if="!status" role="status">{{ t('working') }}</p>
    </section>
  </main>
</template>
