<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { readAdministration, saveUser, setInactivity } from '../auth/transport'
import type { Administration, ManagedUser } from '../auth/transport'
import { t } from '../localization'
import type { MessageKey } from '../localization'

const labels = new Map<string, MessageKey>([
  ['owner', 'owner'], ['manager', 'manager'], ['cashier', 'cashier'], ['inventory_clerk', 'inventoryClerk'],
])
const codes = new Map<unknown, MessageKey>([
  ['locked', 'locked'], ['forbidden', 'forbidden'], ['last_owner', 'lastOwner'],
  ['unknown_account', 'unknownAccount'], ['duplicate_username', 'duplicateUsername'],
  ['invalid_profile', 'invalidProfile'], ['password_policy', 'passwordPolicy'],
])
const data = ref<Administration | null>(null)
const busy = ref(false)
const message = ref<MessageKey | null>(null)
const failed = ref(false)
const editing = ref(false)
const id = ref<string | null>(null)
const username = ref('')
const displayName = ref('')
const active = ref(true)
const roles = ref<string[]>([])
const password = ref('')
const inactivity = ref(300)

async function load() {
  data.value = await readAdministration()
  inactivity.value = data.value.inactivitySeconds
}

async function run(action: () => Promise<void>, saved = false) {
  if (busy.value) return
  busy.value = true
  message.value = null
  try {
    await action()
    failed.value = false
    if (saved) message.value = 'saved'
  } catch (error) {
    failed.value = true
    message.value = codes.get(error) ?? 'databaseUnavailable'
  } finally {
    busy.value = false
  }
}

function edit(user?: ManagedUser) {
  id.value = user?.id ?? null
  username.value = user?.username ?? ''
  displayName.value = user?.displayName ?? ''
  active.value = user?.active ?? true
  roles.value = [...(user?.roles ?? [])]
  password.value = ''
  editing.value = true
  message.value = null
}

function submitUser() {
  const edit = { id: id.value, username: username.value, displayName: displayName.value, active: active.value, roles: roles.value, password: password.value || null }
  password.value = ''
  void run(async () => {
    await saveUser(edit)
    editing.value = false
    await load()
  }, true)
}

onMounted(() => void run(load))
</script>

<template>
  <section class="grid gap-5">
    <h1 class="text-3xl font-black">{{ t('settings') }}</h1>
    <p v-if="message" :role="failed ? 'alert' : 'status'" class="rounded-lg bg-white p-3">{{ t(message) }}</p>
    <p v-if="busy" role="status">{{ t('working') }}</p>
    <button v-if="!data && !busy" type="button" class="min-h-11 rounded-lg border px-3" @click="run(load)">{{ t('retry') }}</button>
    <template v-if="data">
      <form class="grid gap-3 rounded-xl border border-mk-line bg-white p-4" @submit.prevent="run(async () => { await setInactivity(inactivity); await load() }, true)">
        <h2 class="text-xl font-bold">{{ t('security') }}</h2>
        <label class="grid gap-1">
          {{ t('idleSeconds') }}
          <input v-model.number="inactivity" type="number" required min="0" max="86400" class="min-h-11 rounded border border-mk-line px-3" />
        </label>
        <button type="submit" :disabled="busy" class="min-h-11 w-fit rounded-lg bg-mk-brown px-4 text-white">{{ t('save') }}</button>
      </form>
      <div class="grid gap-3 rounded-xl border border-mk-line bg-white p-4">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h2 class="text-xl font-bold">{{ t('users') }}</h2>
          <button type="button" :disabled="busy" class="min-h-11 rounded-lg bg-mk-brown px-4 text-white" @click="edit()">{{ t('newUser') }}</button>
        </div>
        <ul class="divide-y divide-mk-line">
          <li v-for="user in data.users" :key="user.id" class="flex flex-wrap items-center justify-between gap-3 py-3">
            <div class="min-w-0 break-words">
              <p class="font-bold">{{ user.displayName }} <bdi class="text-sm font-normal">{{ user.username }}</bdi></p>
              <p class="text-sm">{{ t(user.active ? 'active' : 'disabled') }} · {{ user.roles.map(role => t(labels.get(role) ?? 'roles')).join(' · ') }}</p>
            </div>
            <button type="button" :disabled="busy" class="min-h-11 rounded-lg border px-3" @click="edit(user)">{{ t('edit') }}</button>
          </li>
        </ul>
        <form v-if="editing" class="grid gap-4 border-t border-mk-line pt-4" @submit.prevent="submitUser">
          <label class="grid gap-1">{{ t('displayName') }}<input v-model="displayName" required maxlength="120" class="min-h-11 rounded border px-3" /></label>
          <label class="grid gap-1">{{ t('username') }}<input v-model="username" required maxlength="64" dir="ltr" autocapitalize="none" class="min-h-11 rounded border px-3" /></label>
          <fieldset class="grid gap-1">
            <legend>{{ t('roles') }}</legend>
            <label v-for="role in data.roles" :key="role" class="flex min-h-11 items-center gap-2"><input v-model="roles" type="checkbox" :value="role" />{{ t(labels.get(role) ?? 'roles') }}</label>
          </fieldset>
          <label class="flex min-h-11 items-center gap-2"><input v-model="active" type="checkbox" />{{ t('active') }}</label>
          <label class="grid gap-1">{{ t(id ? 'resetPassword' : 'password') }}<input v-model="password" type="password" :required="!id" maxlength="256" autocomplete="new-password" class="min-h-11 rounded border px-3" /></label>
          <div class="flex gap-2">
            <button type="submit" :disabled="busy" class="min-h-11 rounded-lg bg-mk-brown px-4 text-white">{{ t('save') }}</button>
            <button type="button" :disabled="busy" class="min-h-11 rounded-lg border px-4" @click="editing = false; password = ''">{{ t('dismiss') }}</button>
          </div>
        </form>
      </div>
    </template>
  </section>
</template>
