<script setup lang="ts">
import { invoke } from '@tauri-apps/api/core'
import { ref } from 'vue'
import { t } from '../localization'
import { useRequest } from '../pos/useRequest'

const props = defineProps<{ demo: boolean }>()
const emit = defineEmits<{ changed: [demo: boolean] }>()
const { busy, error, run } = useRequest()
const dialog = ref<HTMLDialogElement>()
const password = ref('')
function open() {
  password.value = ''
  error.value = undefined
  dialog.value?.showModal()
}
function confirm() {
  if (busy.value) return
  const secret = password.value
  password.value = ''
  void run(() => invoke<boolean>('demo_action', { load: !props.demo, password: secret }), result => {
    dialog.value?.close()
    emit('changed', result)
  })
}
</script>

<template>
  <section class="surface pos-form">
    <h2 class="text-xl font-black">{{ t('demoTitle') }}</h2>
    <p class="text-sm text-mk-muted">{{ t('demoDescription') }}</p>
    <button type="button" class="ui-button w-fit px-4" :disabled="busy" @click="open">{{ t(demo ? 'demoRemove' : 'demoLoad') }}</button>
    <dialog ref="dialog" class="surface table-dialog" :aria-label="t('demoTitle')" @close="password = ''">
      <form class="pos-form" @submit.prevent="confirm">
        <h2 class="text-xl font-black">{{ t(demo ? 'demoRemove' : 'demoLoad') }}</h2>
        <p>{{ t(demo ? 'demoRemoveConfirm' : 'demoEnterConfirm') }}</p>
        <label>{{ t('adminPassword') }}<input v-model="password" type="password" autocomplete="current-password" maxlength="256" required class="pos-input" :disabled="busy" /></label>
        <p v-if="error" role="alert" class="text-mk-red">{{ t(error) }}</p>
        <div class="pos-tools">
          <button type="submit" class="ui-primary px-4" :disabled="busy">{{ t(busy ? 'working' : 'confirmInvoiceChange') }}</button>
          <button type="button" class="ui-button px-4" :disabled="busy" @click="dialog?.close()">{{ t('dismiss') }}</button>
        </div>
      </form>
    </dialog>
  </section>
</template>
