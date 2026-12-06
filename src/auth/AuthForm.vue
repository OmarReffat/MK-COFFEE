<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { t } from '../localization'
import type { MessageKey } from '../localization'
import type { Request } from './transport'

const props = defineProps<{
  mode: 'setup' | 'locked' | 'screen_locked' | 'change'
  busy: boolean
  error: MessageKey | null
}>()
const emit = defineEmits<{ submit: [request: Request] }>()
const name = ref('')
const username = ref('')
const current = ref('')
const password = ref('')
const confirmation = ref('')
const visible = ref(false)
const form = ref<HTMLFormElement | null>(null)

onMounted(() => form.value?.querySelector('input')?.focus())

function submit() {
  if (props.busy) return
  if (props.mode === 'setup') {
    emit('submit', { type: 'setup', name: name.value, username: username.value, password: password.value, confirmation: confirmation.value })
  } else if (props.mode === 'change') {
    emit('submit', { type: 'change_password', current: current.value, password: password.value, confirmation: confirmation.value })
  } else if (props.mode === 'screen_locked') {
    emit('submit', { type: 'unlock', password: password.value })
  } else {
    emit('submit', { type: 'login', username: username.value, password: password.value })
  }
  current.value = ''
  password.value = ''
  confirmation.value = ''
}
</script>

<template>
  <form ref="form" class="grid gap-4" :aria-busy="busy" @submit.prevent="submit">
    <h1 class="text-2xl font-black">{{ t(mode === 'setup' ? 'ownerSetup' : mode === 'change' ? 'changePassword' : mode === 'screen_locked' ? 'unlock' : 'login') }}</h1>
    <p v-if="error" role="alert" class="rounded-lg bg-mk-bg p-3 text-mk-red">{{ t(error) }}</p>
    <fieldset :disabled="busy" class="grid gap-4">
      <label v-if="mode === 'setup'" class="grid gap-1 font-bold">
        {{ t('displayName') }}
        <input v-model="name" name="displayName" required maxlength="120" autocomplete="name" class="min-h-11 rounded-lg px-3" />
      </label>
      <label v-if="mode === 'setup' || mode === 'locked'" class="grid gap-1 font-bold">
        {{ t('username') }}
        <input v-model="username" name="username" required maxlength="64" dir="ltr" autocomplete="username" autocapitalize="none" spellcheck="false" class="min-h-11 rounded-lg px-3" />
        <span v-if="mode === 'setup'" class="text-sm font-normal text-mk-muted">{{ t('usernameGuidance') }}</span>
      </label>
      <label v-if="mode === 'change'" class="grid gap-1 font-bold">
        {{ t('currentPassword') }}
        <input v-model="current" name="current" :type="visible ? 'text' : 'password'" required autocomplete="current-password" class="min-h-11 rounded-lg px-3" />
      </label>
      <label class="grid gap-1 font-bold">
        {{ t('password') }}
        <input v-model="password" name="password" :type="visible ? 'text' : 'password'" required maxlength="256" :autocomplete="mode === 'locked' || mode === 'screen_locked' ? 'current-password' : 'new-password'" class="min-h-11 rounded-lg px-3" />
        <span v-if="mode === 'setup' || mode === 'change'" class="text-sm font-normal text-mk-muted">{{ t('passwordGuidance') }}</span>
      </label>
      <label v-if="mode === 'setup' || mode === 'change'" class="grid gap-1 font-bold">
        {{ t('confirmation') }}
        <input v-model="confirmation" name="confirmation" :type="visible ? 'text' : 'password'" required maxlength="256" autocomplete="new-password" class="min-h-11 rounded-lg px-3" />
      </label>
      <label class="flex min-h-11 items-center gap-2">
        <input v-model="visible" type="checkbox" />
        {{ t('showPassword') }}
      </label>
      <button type="submit" class="ui-primary px-4">
        {{ t(busy ? 'working' : mode === 'setup' ? 'ownerSetup' : mode === 'change' ? 'changePassword' : mode === 'screen_locked' ? 'unlock' : 'login') }}
      </button>
    </fieldset>
  </form>
</template>
