<script setup lang="ts">
import { computed, inject, nextTick, onMounted, ref } from 'vue'
import { useRoute } from 'vue-router'
import { canAccess } from '../auth/permissions'
import { t } from '../localization'
import { minorInput, money, parseMinor } from '../pos/transport'
import type { Method } from '../pos/transport'
import { useRequest } from '../pos/useRequest'
import CategoryEditor from '../shop/CategoryEditor.vue'
import DateFilter from '../shop/DateFilter.vue'
import { businessDate, displayName, exportCsv, finance, methods, purchaseUnits, shop } from '../shop/transport'
import type { Inventory, Ledger, LedgerRow, PurchaseLine } from '../shop/transport'

const route = useRoute()
const purchase = route.path === '/purchases'
const allowed = inject(canAccess, () => false)
const manageable = computed(() => allowed(purchase ? 'purchases.manage' : 'expenses.manage'))
const resource = purchase ? 'purchases' : 'expenses'
const newLabel = purchase ? 'newPurchase' : 'newExpense'
const { busy, error, run } = useRequest()
const ledger = ref<Ledger>()
const stock = ref<Inventory>()
const dialog = ref<HTMLDialogElement>()
const confirm = ref<HTMLDialogElement>()
const selected = ref<LedgerRow>()
const locatedRecord = ref<HTMLElement[]>()
const replacement = ref<LedgerRow>()
const correctionReason = ref('')
const cancelReason = ref('')
const from = ref(typeof route.query.date === 'string' ? route.query.date : businessDate())
const to = ref(from.value)
const search = ref('')
const filterCategory = ref('')
const date = ref(businessDate())
const notes = ref('')
const method = ref<Method>('cash')
const supplier = ref('')
const reference = ref('')
const category = ref('')
const description = ref('')
const expenseAmount = ref('')
type EditorLine = Omit<PurchaseLine, 'total'> & { amount: string }
const lines = ref<EditorLine[]>([])
let operation = ''

function load() {
  return run(() => finance<Ledger>({type: resource, from: from.value, to: to.value, search: search.value,
    ...(purchase ? {} : {category: filterCategory.value})}), value => { ledger.value = value })
}
function period(start: string, end: string) { from.value = start; to.value = end; void load() }
function addLine(itemId = '') {
  lines.value.push({itemId, quantity: 1, unit: 'each', packageSize: 1, amount: ''})
  if (itemId) setItem(lines.value[lines.value.length - 1]!)
}
function setItem(line: EditorLine) {
  const item = stock.value?.items.find(item => item.id === line.itemId)
  if (!item) return
  line.unit = item.unit === 'g' || item.unit === 'ml' ? item.unit : 'each'
  line.packageSize = item.packageSize
}
async function open(itemId = '') {
  operation = crypto.randomUUID()
  replacement.value = undefined
  correctionReason.value = ''
  date.value = businessDate()
  notes.value = ''
  method.value = 'cash'
  supplier.value = reference.value = description.value = expenseAmount.value = category.value = ''
  lines.value = []
  error.value = undefined
  dialog.value?.showModal()
  if (purchase) await run(() => shop<Inventory>({type: 'inventory'}), value => { stock.value = value; addLine(itemId) })
}
async function correct(row: LedgerRow) {
  await open()
  replacement.value = row
  date.value = row.date
  method.value = row.method
  notes.value = row.notes
  category.value = row.categoryId ?? ''
  description.value = row.description ?? ''
  expenseAmount.value = minorInput(row.amount)
}
async function save() {
  const todayRecord = {id: operation, date: date.value, notes: notes.value, method: method.value}
  let saved = false
  await run(() => purchase
    ? finance({type: 'purchase', ...todayRecord, supplier: supplier.value, reference: reference.value,
      lines: lines.value.map(({amount, ...line}) => ({...line, total: parseMinor(amount) ?? -1}))})
    : finance({type: 'expense', ...todayRecord, category: category.value, description: description.value, amount: parseMinor(expenseAmount.value) ?? -1,
      replaces: replacement.value?.id ?? null, reason: replacement.value ? correctionReason.value : null}),
  () => { saved = true; dialog.value?.close() })
  if (saved) {
    if (date.value < from.value) from.value = date.value
    if (date.value > to.value) to.value = date.value
    await load()
  }
}
function showCancel(row: LedgerRow) {
  selected.value = row
  cancelReason.value = ''
  error.value = undefined
  confirm.value?.showModal()
}
async function cancel() {
  if (!selected.value) return
  let saved = false
  await run(() => finance({type: purchase ? 'cancel_purchase' : 'cancel_expense', id: selected.value?.id, reason: cancelReason.value}),
    () => { saved = true; confirm.value?.close() })
  if (saved) await load()
}
function download() {
  void run(() => exportCsv('mk-coffee-' + resource + '.csv', [[t('dateShop'), t(purchase ? 'supplierName' : 'descriptionShop'), t('paymentMethod'), t('shopTotal'), t('invoiceStatus')],
    ...(ledger.value?.rows ?? []).map(row => [row.date, purchase ? row.supplier : row.description, t(row.method), row.amount / 100,
      row.cancelledAt ? t('cancelledShop') : t('invoicePaid')])]), () => {})
}
onMounted(async () => {
  await load()
  if (route.query.record) {
    await nextTick()
    locatedRecord.value?.[0]?.scrollIntoView({ block: 'nearest' })
  }
  if (manageable.value && route.query.new === '1') await open()
  if (manageable.value && typeof route.query.item === 'string') await open(route.query.item)
})
</script>
<template>
  <section class="pos-workspace">
    <header class="pos-heading"><h1 class="pos-title">{{ t(resource) }}</h1><div class="pos-tools">
      <button v-if="manageable" class="ui-primary px-3" :disabled="busy" @click="open()">{{ t(newLabel) }}</button>
      <button v-if="ledger" class="ui-button px-3" @click="download">{{ t('exportCsv') }}</button>
    </div></header>
    <DateFilter @change="period" />
    <form class="surface pos-form shop-fields" @submit.prevent="load">
      <label>{{ t('searchStock') }}<input v-model="search" type="search" class="pos-input" /></label>
      <label v-if="!purchase">{{ t('category') }}<select v-model="filterCategory" class="pos-input">
        <option value="">{{ t('allCategories') }}</option>
        <option v-for="entry in ledger?.categories" :key="entry.id" :value="entry.id">{{ displayName(entry) }}</option>
      </select></label>
      <button class="ui-button px-3" :disabled="busy">{{ t('applyShop') }}</button>
    </form>
    <CategoryEditor v-if="!purchase && manageable && ledger?.categories" :categories="ledger.categories" expense @saved="ledger.categories = $event" />
    <p v-if="busy" role="status">{{ t('working') }}</p>
    <p v-if="error" role="alert" class="text-mk-red">{{ t(error) }}</p>
    <p v-if="ledger" class="surface p-3 font-bold">{{ t('shopTotal') }} · <bdi>{{ money(ledger.total) }}</bdi></p>
    <p v-if="ledger && !ledger.rows.length" class="surface p-3">{{ t('noRecords') }}</p>
    <details v-for="row in ledger?.rows" :key="row.id" :ref="route.query.record === row.id ? 'locatedRecord' : undefined" :open="route.query.record === row.id || undefined" class="surface pos-form">
      <summary class="flex gap-3 flex-wrap cursor-pointer min-h-11 items-center">
        <strong>{{ purchase ? row.supplier || t('purchase') : row.description }}</strong><time>{{ row.date }}</time>
        <bdi>{{ money(row.amount) }}</bdi><span v-if="row.cancelledAt" class="text-mk-red">{{ t('cancelledShop') }}</span>
      </summary>
      <p>{{ t(row.method) }} <span v-if="row.actor">· {{ row.actor }}</span> <span v-if="row.reference">· {{ row.reference }}</span></p>
      <p v-if="row.name">{{ displayName({name: row.name, translated: row.translated}) }}</p>
      <p v-if="row.notes">{{ row.notes }}</p><p v-if="row.reason">{{ row.reason }}</p>
      <ul v-if="row.lines" class="shop-stat-list">
        <li v-for="line in row.lines" :key="line.name">{{ line.name }} · {{ line.packages }} {{ t(line.unit) }} × {{ line.packageSize }} = {{ line.quantity }} · <bdi>{{ money(line.amount) }}</bdi></li>
      </ul>
      <button v-if="!purchase && allowed('cash.manage') && !row.cancelledAt" type="button" class="ui-button px-3 w-fit" @click="correct(row)">{{ t('correctExpense') }}</button>
      <button v-if="allowed('cash.manage') && !row.cancelledAt" type="button" class="ui-button px-3 w-fit text-mk-red" @click="showCancel(row)">{{ t('cancelRecord') }}</button>
    </details>
    <dialog ref="dialog" class="surface table-dialog" :aria-label="t(newLabel)">
      <form class="pos-form" @submit.prevent="save">
        <h2 class="text-xl font-black">{{ t(replacement ? 'correctExpense' : newLabel) }}</h2>
        <div class="shop-fields">
          <label>{{ t('dateShop') }}<input v-model="date" type="date" required class="pos-input" /></label>
          <label>{{ t('paymentMethod') }}<select v-model="method" class="pos-input"><option v-for="option in methods" :key="option" :value="option">{{ t(option) }}</option></select></label>
        </div>
        <template v-if="purchase">
          <div class="shop-fields">
            <label>{{ t('supplierName') }}<input v-model="supplier" maxlength="120" class="pos-input" /></label>
            <label>{{ t('supplierReference') }}<input v-model="reference" maxlength="120" class="pos-input" /></label>
          </div>
          <div v-for="(line, index) in lines" :key="index" class="shop-fields border-t border-mk-line pt-3">
            <label>{{ t('stockItem') }}<select v-model="line.itemId" class="pos-input" required @change="setItem(line)">
              <option value="" disabled>{{ t('stockItem') }}</option>
              <option v-for="item in stock?.items.filter(item => item.active)" :key="item.id" :value="item.id">{{ displayName(item) }} · {{ t(item.unit) }}</option>
            </select></label>
            <label>{{ t('quantity') }}<input v-model.number="line.quantity" type="number" required min="1" class="pos-input" /></label>
            <label>{{ t('purchaseUnit') }}<select v-model="line.unit" class="pos-input">
              <option v-for="unit in purchaseUnits" :key="unit" :value="unit">{{ t(unit) }}</option>
            </select></label>
            <label v-if="['pack', 'box', 'carton'].includes(line.unit)">{{ t('packageSize') }}<input v-model.number="line.packageSize" type="number" required min="1" class="pos-input" /></label>
            <label>{{ t('totalCost') }}<input v-model="line.amount" inputmode="decimal" required class="pos-input" /></label>
            <button v-if="lines.length > 1" type="button" class="ui-button px-3" @click="lines.splice(index, 1)">{{ t('removeRow') }}</button>
          </div>
          <button type="button" class="ui-button px-3 w-fit" :disabled="busy || lines.length >= 100" @click="addLine()">{{ t('addLine') }}</button>
        </template>
        <template v-else>
          <label>{{ t('category') }}<select v-model="category" class="pos-input" required>
            <option value="" disabled>{{ t('category') }}</option>
            <option v-for="entry in ledger?.categories?.filter(row => row.active)" :key="entry.id" :value="entry.id">{{ displayName(entry) }}</option>
          </select></label>
          <label>{{ t('descriptionShop') }}<input v-model="description" required maxlength="300" class="pos-input" /></label>
          <label>{{ t('shopTotal') }}<input v-model="expenseAmount" inputmode="decimal" required class="pos-input" /></label>
        </template>
        <label v-if="replacement">{{ t('cancelDeleteReason') }}<input v-model="correctionReason" required maxlength="300" class="pos-input" /></label>
        <label>{{ t('notesShop') }}<textarea v-model="notes" maxlength="500" class="pos-input" /></label>
        <p v-if="error" role="alert">{{ t(error) }}</p>
        <div class="pos-tools"><button class="ui-primary px-3" :disabled="busy || (purchase && !lines.length)">{{ t('save') }}</button>
          <button type="button" class="ui-button px-3" @click="dialog?.close()">{{ t('dismiss') }}</button></div>
      </form>
    </dialog>
    <dialog ref="confirm" class="surface table-dialog" :aria-label="t('cancelRecord')">
      <form class="pos-form" @submit.prevent="cancel">
        <label>{{ t('cancelDeleteReason') }}<input v-model="cancelReason" required maxlength="300" class="pos-input" /></label>
        <p v-if="error" role="alert">{{ t(error) }}</p>
        <div class="pos-tools"><button class="ui-primary px-3" :disabled="busy">{{ t('cancelRecord') }}</button>
          <button type="button" class="ui-button px-3" @click="confirm?.close()">{{ t('dismiss') }}</button></div>
      </form>
    </dialog>
  </section>
</template>
