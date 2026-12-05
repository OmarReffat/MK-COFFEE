<script setup lang="ts">
import { nextTick, onMounted, ref } from 'vue'
import { readAdministration, saveUser, setInactivity } from '../auth/transport'
import type { Administration, ManagedUser } from '../auth/transport'
import { t } from '../localization'
import type { MessageKey } from '../localization'

const labels = new Map<string, MessageKey>([
  ['owner', 'owner'], ['manager', 'manager'], ['cashier', 'cashier'], ['inventory_clerk', 'inventoryClerk'],
])
const codes = new Map<unknown, MessageKey>([
  ['locked', 'locked'], ['forbidden', 'forbidden'], ['last_owner', 'lastOwner'],
  ['unknown_account', 'unknownAccount'],
  ['invalid_profile', 'invalidProfile'],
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
type UserField = 'displayName' | 'username' | 'roles' | 'password'
const fieldErrors = ref<Partial<Record<UserField, MessageKey>>>({})
const userForm = ref<HTMLFormElement | null>(null)

async function focusInvalidField() {
  await nextTick()
  userForm.value?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus()
}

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
  fieldErrors.value = {}
  editing.value = true
  message.value = null
}

function submitUser() {
  if (busy.value) return

  const name = displayName.value.trim()
  const rawUsername = username.value.trim()
  const normalizedUsername = rawUsername.toLowerCase()
  const errors: Partial<Record<UserField, MessageKey>> = {}
  if (!name || [...name].length > 120 || [...name].some(character => {
    const code = character.charCodeAt(0)
    return code < 32 || (code >= 127 && code <= 159)
  })) {
    errors.displayName = 'displayNameValidation'
  }
  if (!/^[A-Za-z0-9._-]{3,64}$/.test(rawUsername)) {
    errors.username = 'usernameGuidance'
  } else if (data.value?.users.some(user => user.id !== id.value && user.username.toLowerCase() === normalizedUsername)) {
    errors.username = 'duplicateUsername'
  }
  if (!roles.value.length) errors.roles = 'rolesRequired'
  if ((!id.value || password.value) && ([...password.value].length < 12 || new TextEncoder().encode(password.value).length > 256)) {
    errors.password = 'passwordPolicy'
  }
  fieldErrors.value = errors
  message.value = null
  if (Object.keys(errors).length) {
    void focusInvalidField()
    return
  }

  const payload = { id: id.value, username: normalizedUsername, displayName: name, active: active.value, roles: [...roles.value], password: password.value || null }
  void run(async () => {
    try {
      await saveUser(payload)
    } catch (error) {
      if (error === 'duplicate_username') {
        fieldErrors.value.username = 'duplicateUsername'
      } else if (error === 'password_policy') {
        fieldErrors.value.password = 'passwordPolicy'
      } else {
        throw error
      }
      // The field is still disabled until the save operation finishes.
      return
    }
    password.value = ''
    editing.value = false
    message.value = 'saved'
    await load()
  }).then(focusInvalidField)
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
        <form v-if="editing" ref="userForm" novalidate class="grid gap-4 border-t border-mk-line pt-4" @submit.prevent="submitUser">
          <label class="grid gap-1">
            {{ t('displayName') }}
            <input v-model="displayName" required :disabled="busy" :aria-invalid="!!fieldErrors.displayName" :aria-describedby="fieldErrors.displayName ? 'user-name-error' : undefined" class="min-h-11 rounded border px-3" @input="delete fieldErrors.displayName" />
            <span v-if="fieldErrors.displayName" id="user-name-error" role="alert" class="text-sm text-mk-red">{{ t(fieldErrors.displayName) }}</span>
          </label>
          <label class="grid gap-1">
            {{ t('username') }}
            <input v-model="username" required :disabled="busy" :aria-invalid="!!fieldErrors.username" :aria-describedby="fieldErrors.username === 'duplicateUsername' ? 'user-username-guide user-username-error' : 'user-username-guide'" dir="ltr" autocapitalize="none" spellcheck="false" class="min-h-11 rounded border px-3" @input="delete fieldErrors.username" />
            <span id="user-username-guide" :role="fieldErrors.username === 'usernameGuidance' ? 'alert' : undefined" :class="fieldErrors.username === 'usernameGuidance' ? 'text-mk-red' : 'text-mk-muted'" class="text-sm">{{ t('usernameGuidance') }}</span>
            <span v-if="fieldErrors.username && fieldErrors.username !== 'usernameGuidance'" id="user-username-error" role="alert" class="text-sm text-mk-red">{{ t(fieldErrors.username) }}</span>
          </label>
          <fieldset :disabled="busy" :aria-describedby="fieldErrors.roles ? 'user-roles-error' : undefined" class="grid gap-1">
            <legend>{{ t('roles') }}</legend>
            <label v-for="role in data.roles" :key="role" class="flex min-h-11 items-center gap-2"><input v-model="roles" type="checkbox" :value="role" :aria-invalid="!!fieldErrors.roles" @change="delete fieldErrors.roles" />{{ t(labels.get(role) ?? 'roles') }}</label>
            <span v-if="fieldErrors.roles" id="user-roles-error" role="alert" class="text-sm text-mk-red">{{ t(fieldErrors.roles) }}</span>
          </fieldset>
          <label class="flex min-h-11 items-center gap-2"><input v-model="active" :disabled="busy" type="checkbox" />{{ t('active') }}</label>
          <label class="grid gap-1">
            {{ t(id ? 'resetPassword' : 'password') }}
            <input v-model="password" type="password" :required="!id" :disabled="busy" :aria-invalid="!!fieldErrors.password" aria-describedby="user-password-guide" autocomplete="new-password" class="min-h-11 rounded border px-3" @input="delete fieldErrors.password" />
            <span id="user-password-guide" :role="fieldErrors.password ? 'alert' : undefined" :class="fieldErrors.password ? 'text-mk-red' : 'text-mk-muted'" class="text-sm">{{ t('passwordPolicy') }}</span>
          </label>
          <div class="flex gap-2">
            <button type="submit" :disabled="busy" class="min-h-11 rounded-lg bg-mk-brown px-4 text-white">{{ t('save') }}</button>
            <button type="button" :disabled="busy" class="min-h-11 rounded-lg border px-4" @click="editing = false; password = ''">{{ t('dismiss') }}</button>
          </div>
        </form>
      </div>
    </template>
  </section>
</template>
