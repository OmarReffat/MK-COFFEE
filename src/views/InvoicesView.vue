<script setup lang="ts">
import { FileText, Printer } from '@lucide/vue'
import { inject, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { canAccess } from '../auth/permissions'
import ReceiptView from '../components/ReceiptView.vue'
import { t } from '../localization'
import { invoiceAdmin, invoiceStatusMessage, money, netSales, posAction, printReceipt, timestamp } from '../pos/transport'
import type { Invoice, InvoiceSummary, Method, ReversePreview } from '../pos/transport'
import { useRequest } from '../pos/useRequest'

const route = useRoute()
const router = useRouter()
const allowed = inject(canAccess, () => false)
const deleted = route.query.deleted === '1'
const adminDialog = ref<HTMLDialogElement>()
const adminOpen = ref(false)
const preview = ref<ReversePreview>()
const remove = ref(false)
const restoreStock = ref(false)
const directOnly = ref(false)
const reason = ref('')
const password = ref('')
const reveal = ref(false)
const collected = ref<number>()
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
  void run(async () => {
    const records = deleted
      ? await invoiceAdmin<InvoiceSummary[]>({ type: 'deleted_history', before })
      : await posAction<InvoiceSummary[]>({ type: 'invoices', ...applied.value, before })
    return records
  }, records => {
    invoices.value = append ? [...(invoices.value ?? []), ...records] : records
    hasMore.value = records.length === 25
  })
}

function openReceipt() {
  if (!requested || !Number.isSafeInteger(requested) || requested <= 0) { error.value = 'invalidFilter'; return }
  void run(() => deleted
    ? invoiceAdmin<Invoice>({ type: 'deleted_invoice', number: requested })
    : posAction<Invoice>({ type: 'invoice', number: requested }), result => { receipt.value = result })
}

function print() {
  if (!receipt.value || deleted) return
  const number = receipt.value.number
  void run(() => printReceipt(number), () => {})
}

function openAdmin(removeInvoice: boolean) {
  if (!receipt.value) return
  remove.value = removeInvoice
  restoreStock.value = false
  directOnly.value = false
  reason.value = ''
  password.value = ''
  reveal.value = false
  const number = receipt.value.number
  void run(() => invoiceAdmin<ReversePreview>({ type: 'preview', number }), result => {
    preview.value = result
    adminOpen.value = true
    adminDialog.value?.showModal()
  })
}
function confirmAdmin() {
  const current = receipt.value
  if (!current || busy.value) return
  const secret = password.value
  password.value = ''
  const action = { number: current.number, delete: remove.value, reason: reason.value }
  void run(() => invoiceAdmin<Invoice>(restoreStock.value && directOnly.value ? { type: 'reverse_direct', ...action }
    : { type: 'reverse', restoreStock: restoreStock.value, ...action }, secret), updated => {
    adminDialog.value?.close()
    if (updated.status === 'deleted') {
      void router.push({ path: '/invoices', query: { deleted: '1', number: String(updated.number) } })
    } else {
      receipt.value = updated
    }
  })
}

onMounted(() => {
  if (requested === null) {
    load()
    if (!deleted && allowed('reports.sales.read')) void netSales().then(value => { collected.value = value }).catch(() => {})
  } else {
    openReceipt()
  }
})
</script>

<template>
  <section class="pos-workspace">
    <header class="pos-heading receipt-toolbar">
      <h1 class="pos-title"><FileText :size="23" aria-hidden="true" />{{ t(requested === null ? (deleted ? 'deletedInvoices' : 'invoiceHistory') : 'invoicePreview') }}</h1>
      <div class="pos-tools">
        <RouterLink v-if="requested !== null || deleted" to="/invoices" class="ui-button px-3">{{ t('invoiceHistory') }}</RouterLink>
        <RouterLink v-if="!deleted && allowed('invoices.admin')" :to="{ path: '/invoices', query: { deleted: '1' } }" class="ui-button px-3">{{ t('deletedInvoices') }}</RouterLink>
      </div>
    </header>
    <p v-if="busy" class="receipt-toolbar" role="status">{{ t('working') }}</p>
    <p v-if="error && !adminOpen" class="receipt-toolbar text-mk-red" role="alert">{{ t(error) }}</p>
    <button v-if="error && requested !== null && !receipt" type="button" class="ui-button receipt-toolbar w-fit px-3" @click="openReceipt">{{ t('retry') }}</button>

    <template v-if="receipt">
      <div class="surface pos-form receipt-toolbar">
        <div v-if="!deleted" class="pos-tools items-end">
          <label class="grid gap-1">{{ t('paperWidth') }}
            <select v-model="width" class="pos-input" :disabled="busy"><option value="58">{{ t('paper58') }}</option><option value="80">{{ t('paper80') }}</option></select>
          </label>
          <button class="ui-primary gap-2 px-4" type="button" :disabled="busy" @click="print"><Printer :size="18" aria-hidden="true" />{{ t('printReceipt') }}</button>
        </div>
        <p v-if="!deleted" class="text-sm text-mk-muted">{{ t('printStillAvailable') }}</p>
        <div v-if="!deleted && allowed('invoices.admin')" class="pos-tools">
          <button v-if="receipt.status !== 'cancelled'" type="button" class="ui-button px-3 text-mk-red" :disabled="busy" @click="openAdmin(false)">{{ t('cancelInvoice') }}</button>
          <button type="button" class="ui-button px-3 text-mk-red" :disabled="busy" @click="openAdmin(true)">{{ t('deleteInvoice') }}</button>
        </div>
      </div>
      <ReceiptView :invoice="receipt" :width="width" />
      <section v-if="receipt.administration?.length" class="surface pos-form receipt-toolbar">
        <h2 class="font-black">{{ t('invoiceAudit') }}</h2>
        <p v-for="event in receipt.administration" :key="event.action">
          {{ t(event.action === 'delete' ? 'invoiceDeleted' : 'invoiceCancelled') }} ·
          <bdi>{{ event.actorName }}</bdi> · {{ timestamp(event.recordedAt) }} · {{ event.reason }}
          <span v-if="event.restoredStock">· {{ t('stockReturned') }}</span>
        </p>
      </section>
    </template>

    <template v-else-if="requested === null">
      <p v-if="collected !== undefined" class="surface p-3 font-bold">{{ t('netSales') }} · <bdi>{{ money(collected) }}</bdi></p>
      <form v-if="!deleted" class="surface pos-form invoice-filters" @submit.prevent="load()">
        <label class="grid gap-1">{{ t('invoiceNumber') }}<input v-model="number" inputmode="numeric" dir="ltr" class="pos-input" /></label>
        <label class="grid gap-1">{{ t('invoiceDate') }}<input v-model="date" type="date" class="pos-input" /></label>
        <label class="grid gap-1">{{ t('paymentMethod') }}<select v-model="method" class="pos-input">
          <option value="">{{ t('allMethods') }}</option><option v-for="entry in methods" :key="entry" :value="entry">{{ t(entry) }}</option>
        </select></label>
        <button type="submit" class="ui-primary px-4" :disabled="busy">{{ t('findInvoices') }}</button>
      </form>
      <ul v-if="invoices?.length" class="pos-history">
        <li v-for="invoice in invoices" :key="invoice.number" class="surface">
          <RouterLink class="pos-history-row" :to="{ path: '/invoices', query: { number: String(invoice.number), deleted: deleted ? '1' : undefined } }">
            <span><strong><bdi>#{{ invoice.number }}</bdi> · {{ invoice.tableName ?? t('takeaway') }}</strong><small>{{ timestamp(invoice.issuedAt) }} · <bdi>{{ invoice.cashierName }}</bdi></small></span>
            <span><strong><bdi>{{ money(invoice.totalMinor) }}</bdi></strong><small>{{ t(invoice.method) }} · {{ t(invoiceStatusMessage(invoice.status)) }}</small></span>
          </RouterLink>
        </li>
      </ul>
      <p v-else-if="invoices" class="surface p-5 text-mk-muted">{{ t('noInvoices') }}</p>
      <button v-if="hasMore" type="button" class="ui-button w-fit px-4" :disabled="busy" @click="load(true)">{{ t('moreInvoices') }}</button>
    </template>
    <dialog ref="adminDialog" class="surface table-dialog receipt-toolbar" :aria-label="t(remove ? 'deleteInvoice' : 'cancelInvoice')" @close="password = ''; adminOpen = false">
      <form class="pos-form" @submit.prevent="confirmAdmin">
        <h2 class="text-xl font-black">{{ t(remove ? 'deleteInvoice' : 'cancelInvoice') }}</h2>
        <p>{{ t('financialEffect') }} · <bdi>{{ money(preview?.financialReversalMinor ?? 0) }}</bdi></p>
        <p class="text-sm text-mk-muted">{{ t('localAccountingOnly') }}</p>
        <template v-if="preview?.items.length">
          <label class="flex min-h-11 items-center gap-2"><input v-model="restoreStock" type="checkbox" :disabled="busy" />{{ t('restoreStock') }}</label>
          <label v-if="restoreStock && preview.items.some(item => item.direct === false)" class="flex min-h-11 items-center gap-2">
            <input v-model="directOnly" type="checkbox" :disabled="busy" />{{ t('returnDirectOnly') }}
          </label>
          <ul><li v-for="(item, index) in preview.items" :key="index">{{ item.name }} · {{ item.quantity }} {{ t(item.measure === 'gram' ? 'gram' : item.measure === 'ml' ? 'ml' : 'each') }}</li></ul>
        </template>
        <p v-else>{{ t('noReturnableStock') }}</p>
        <label>{{ t('cancelDeleteReason') }}<input v-model="reason" class="pos-input" maxlength="300" required :disabled="busy" /></label>
        <label>{{ t('adminPassword') }}<input v-model="password" class="pos-input" :type="reveal ? 'text' : 'password'" autocomplete="current-password" maxlength="256" required :disabled="busy" /></label>
        <label class="flex min-h-11 items-center gap-2"><input v-model="reveal" type="checkbox" :disabled="busy" />{{ t('showPassword') }}</label>
        <p v-if="error && adminOpen" role="alert" class="text-mk-red">{{ t(error) }}</p>
        <div class="pos-tools">
          <button class="ui-primary px-4" :disabled="busy">{{ t('confirmInvoiceChange') }}</button>
          <button type="button" class="ui-button px-4" :disabled="busy" @click="adminDialog?.close()">{{ t('dismiss') }}</button>
        </div>
      </form>
    </dialog>
  </section>
</template>
