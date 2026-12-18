<script setup lang="ts">
import { ref } from 'vue'
import { t } from '../localization'
import { useRequest } from '../pos/useRequest'
import { displayName, shop } from './transport'
import type { Category } from './transport'
const props = defineProps<{ categories: Category[]; expense?: boolean }>()
const emit = defineEmits<{ saved: [categories: Category[]] }>()
const { busy, error, run } = useRequest()
const dialog = ref<HTMLDialogElement>()
const id = ref<string | null>(null)
const name = ref('')
const translated = ref('')
const active = ref(true)
function edit(category?: Category) {
  id.value = category?.id ?? null
  name.value = category?.name ?? ''
  translated.value = category?.translated ?? ''
  active.value = category?.active ?? true
  error.value = undefined
  dialog.value?.showModal()
}
function save() {
  void run(() => shop<Category[]>({type: 'category', expense: !!props.expense, category: {
    id: id.value, name: name.value, translated: translated.value, active: active.value,
  }}), result => { emit('saved', result); dialog.value?.close() })
}
</script>
<template>
  <details class="surface pos-form">
    <summary class="cursor-pointer min-h-11 font-bold">{{ t('catalogCategories') }}</summary>
    <div class="pos-tools">
      <button type="button" class="ui-primary px-3" @click="edit()">{{ t('addCategory') }}</button>
      <button v-for="entry in categories" :key="entry.id" type="button" class="ui-button px-3" @click="edit(entry)">
        {{ displayName(entry) }}{{ entry.active ? '' : ' · ' + t('disabled') }}
      </button>
    </div>
    <dialog ref="dialog" class="surface table-dialog" :aria-label="t('catalogCategories')">
      <form class="pos-form" @submit.prevent="save">
        <label>{{ t('category') }}<input v-model="name" class="pos-input" required maxlength="100" /></label>
        <label>{{ t('translatedName') }}<input v-model="translated" class="pos-input" maxlength="100" /></label>
        <label><input v-model="active" type="checkbox" /> {{ t('active') }}</label>
        <p v-if="error" role="alert">{{ t(error) }}</p>
        <div class="pos-tools"><button class="ui-primary px-3" :disabled="busy">{{ t('save') }}</button>
          <button type="button" class="ui-button px-3" @click="dialog?.close()">{{ t('dismiss') }}</button></div>
      </form>
    </dialog>
  </details>
</template>
