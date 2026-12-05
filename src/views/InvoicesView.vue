<script setup lang="ts">
import { FileText, Printer } from '@lucide/vue'
import { onMounted, ref } from 'vue'
import { useRoute } from 'vue-router'
import ReceiptView from '../components/ReceiptView.vue'
import { t } from '../localization'
import { money, posAction, printReceipt, timestamp } from '../pos/transport'
import type { Invoice, InvoiceSummary, Method } from '../pos/transport'
import { useRequest } from '../pos/useRequest'

const route = useRoute()
const { busy, error, run } = useRequest()
const requested = typeof route.query.number === 'string' ? Number(route.query.number) : null
const invoices = ref<InvoiceSummary[]>()
const receipt = ref<Invoice>()
const width = ref<'58' | '80'>('80')
const number = ref('')
const date = ref('')
const method = ref<Method | ''>('')
const applied = ref<{ number: number | null; date: string | null; method: Method | null }>({ number: null, date: null, method: null })
const hasMore = ref(false)
const methods = ['cash', 'card', 'electronic'] as const

function load(append = false) {
  if (!append) {
    const value = number.value.trim().replace(/[٠-٩۰-۹]/g, digit => String(digit.charCodeAt(0) & 15))
    const numeric = Number(value)
    if (value && (!/^\d+$/.test(value) || !Number.isSafeInteger(numeric) || numeric <= 0)) {
      error.value = 'invalidFilter'
      return
    }
    applied.value = { number: value ? numeric : null, date: date.value || null, method: method.value || null }
  }
  const before = append ? invoices.value?.at(-1)?.number ?? null : null
  void run(() => posAction<InvoiceSummary[]>({ type: 'invoices', ...applied.value, before }), records => {
    invoices.value = append ? [...(invoices.value ?? []), ...records] : records
    hasMore.value = records.length === 25
  })
}

function openReceipt() {
  if (!requested || !Number.isSafeInteger(requested) || requested <= 0) { error.value = 'invalidFilter'; return }
  void run(() => posAction<Invoice>({ type: 'invoice', number: requested }), result => { receipt.value = result })
}

function print() {
  if (!receipt.value) return
  const number = receipt.value.number
  void run(() => printReceipt(number), () => {})
}

onMounted(() => { if (requested === null) load(); else openReceipt() })
</script>

<template>
  <section class="pos-workspace">
    <header class="pos-heading receipt-toolbar">
      <h1 class="pos-title"><FileText :size="23" aria-hidden="true" />{{ t(requested === null ? 'invoiceHistory' : 'invoicePreview') }}</h1>
      <RouterLink v-if="requested !== null" to="/invoices" class="ui-button px-3">{{ t('invoiceHistory') }}</RouterLink>
    </header>
    <p v-if="busy" class="receipt-toolbar" role="status">{{ t('working') }}</p>
    <p v-if="error" class="receipt-toolbar text-mk-red" role="alert">{{ t(error) }}</p>
    <button v-if="error && requested !== null && !receipt" type="button" class="ui-button receipt-toolbar w-fit px-3" @click="openReceipt">{{ t('retry') }}</button>

    <template v-if="receipt">
      <div class="surface pos-form receipt-toolbar">
        <div class="pos-tools items-end">
          <label class="grid gap-1">{{ t('paperWidth') }}
            <select v-model="width" class="pos-input" :disabled="busy"><option value="58">{{ t('paper58') }}</option><option value="80">{{ t('paper80') }}</option></select>
          </label>
          <button class="ui-primary gap-2 px-4" type="button" :disabled="busy" @click="print"><Printer :size="18" aria-hidden="true" />{{ t('printReceipt') }}</button>
        </div>
        <p class="text-sm text-mk-muted">{{ t('printStillAvailable') }}</p>
      </div>
      <ReceiptView :invoice="receipt" :width="width" />
    </template>

    <template v-else-if="requested === null">
      <form class="surface pos-form invoice-filters" @submit.prevent="load()">
        <label class="grid gap-1">{{ t('invoiceNumber') }}<input v-model="number" inputmode="numeric" dir="ltr" class="pos-input" /></label>
        <label class="grid gap-1">{{ t('invoiceDate') }}<input v-model="date" type="date" class="pos-input" /></label>
        <label class="grid gap-1">{{ t('paymentMethod') }}<select v-model="method" class="pos-input">
          <option value="">{{ t('allMethods') }}</option><option v-for="entry in methods" :key="entry" :value="entry">{{ t(entry) }}</option>
        </select></label>
        <button type="submit" class="ui-primary px-4" :disabled="busy">{{ t('findInvoices') }}</button>
      </form>
      <ul v-if="invoices?.length" class="pos-history">
        <li v-for="invoice in invoices" :key="invoice.number" class="surface">
          <RouterLink class="pos-history-row" :to="{ path: '/invoices', query: { number: String(invoice.number) } }">
            <span><strong><bdi>#{{ invoice.number }}</bdi> · {{ invoice.tableName ?? t('takeaway') }}</strong><small>{{ timestamp(invoice.issuedAt) }} · <bdi>{{ invoice.cashierName }}</bdi></small></span>
            <span><strong><bdi>{{ money(invoice.totalMinor) }}</bdi></strong><small>{{ t(invoice.method) }}</small></span>
          </RouterLink>
        </li>
      </ul>
      <p v-else-if="invoices" class="surface p-5 text-mk-muted">{{ t('noInvoices') }}</p>
      <button v-if="hasMore" type="button" class="ui-button w-fit px-4" :disabled="busy" @click="load(true)">{{ t('moreInvoices') }}</button>
    </template>
  </section>
</template>
