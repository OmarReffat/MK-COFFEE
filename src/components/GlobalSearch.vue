<script setup lang="ts">
import { Search } from '@lucide/vue'
import { computed, inject, ref } from 'vue'
import { canAccess } from '../auth/permissions'
import { t } from '../localization'
import { normalizedDigits } from '../pos/transport'
import { useRequest } from '../pos/useRequest'
import { home, sections } from '../router/sections'
import { shop } from '../shop/transport'

const groups = {
  products: 'products', beans: 'beans', inventory: 'inventory', tables: 'tables',
  orders: 'openOrders', invoices: 'invoiceHistory', purchases: 'purchases', expenses: 'expenses',
} as const
type Hit = { kind: keyof typeof groups; id: string; name: string; date: string | null }

const allowed = inject(canAccess, () => false)
const dialog = ref<HTMLDialogElement>()
const query = ref('')
const submitted = ref('')
const results = ref<Hit[]>()
const { busy, error, run } = useRequest()
const pages = computed(() => {
  const term = submitted.value.toLowerCase()
  if (!term) return []
  return [home, ...sections.filter(page => allowed(page.permission))]
    .filter(page => t(page.title).toLowerCase().includes(term))
})

function search() {
  const term = normalizedDigits(query.value)
  if (!term || busy.value) return
  submitted.value = term
  results.value = undefined
  void run(() => shop<Hit[]>({type: 'search', query: term}), value => { results.value = value })
}

function destination(hit: Hit) {
  switch (hit.kind) {
    case 'invoices': return {path: '/invoices', query: {number: hit.id}}
    case 'orders': return {path: '/pos', query: {order: hit.id}}
    case 'inventory': return {path: '/inventory', query: {product: hit.id}}
    case 'purchases':
    case 'expenses': return {path: '/' + hit.kind, query: {record: hit.id, date: hit.date}}
    default: return {path: '/' + hit.kind, query: {record: hit.id}}
  }
}
</script>

<template>
  <button type="button" class="ui-button min-w-11 px-2" :aria-label="t('globalSearch')" :title="t('globalSearch')" @click="dialog?.showModal()">
    <Search :size="20" aria-hidden="true" />
  </button>
  <dialog ref="dialog" class="surface table-dialog" :aria-label="t('globalSearch')">
    <div class="pos-form">
      <h2 class="font-black">{{ t('globalSearch') }}</h2>
      <form class="pos-tools" role="search" @submit.prevent="search">
        <input v-model="query" type="search" maxlength="100" autofocus required class="pos-input min-w-0 flex-1"
          :aria-label="t('globalSearchHint')" :placeholder="t('globalSearchHint')" />
        <button class="ui-primary px-3" :disabled="busy">{{ t('globalSearch') }}</button>
      </form>
      <p v-if="busy" role="status">{{ t('working') }}</p>
      <p v-if="error" role="alert">{{ t(error) }}</p>
      <p v-if="results && !results.length && !pages.length" role="status">{{ t('noRecords') }}</p>
      <ul v-if="pages.length || results?.length" class="max-h-[45dvh] overflow-y-auto divide-y divide-mk-line">
        <li v-for="page in pages" :key="page.path">
          <RouterLink :to="page.path" class="ui-button my-1 w-full px-3" @click="dialog?.close()">{{ t(page.title) }}</RouterLink>
        </li>
        <li v-for="hit in results" :key="hit.kind + hit.id">
          <RouterLink :to="destination(hit)" class="ui-button my-1 w-full justify-start gap-2 px-3" @click="dialog?.close()">
            <span class="text-sm text-mk-muted">{{ t(groups[hit.kind]) }}</span><bdi class="break-all">{{ hit.name }}</bdi>
            <time v-if="hit.date" class="text-sm">{{ hit.date }}</time>
          </RouterLink>
        </li>
      </ul>
      <button type="button" class="ui-button w-fit px-3" @click="dialog?.close()">{{ t('dismiss') }}</button>
    </div>
  </dialog>
</template>
