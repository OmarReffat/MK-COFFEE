<script setup lang="ts">
import { Activity, Banknote, Boxes, ClipboardList, Coins, CreditCard, Receipt, TrendingUp } from '@lucide/vue'
import { computed, inject, onMounted, ref } from 'vue'
import { canAccess } from '../auth/permissions'
import { t } from '../localization'
import type { MessageKey } from '../localization'
import { money, parseMinor, timestamp } from '../pos/transport'
import { useRequest } from '../pos/useRequest'
import DateFilter from './DateFilter.vue'
import { businessDate, cashKinds, displayName, exportCsv, finance } from './transport'
import type { Dashboard } from './transport'

defineProps<{ report?: boolean }>()
const allowed = inject(canAccess, () => false)
const { error, busy, run } = useRequest()
const data = ref<Dashboard>()
const choices = ['salesReport', 'profitReport', 'productResults', 'cashMovement', 'inventory', 'lowStockReport'] as const
const tab = ref<typeof choices[number]>('salesReport')
const productCategory = ref('')
const productCategories = computed(() => [...new Set((data.value?.products ?? []).flatMap(row => row.category ? [row.category] : []))])
const rankedProducts = computed(() => (data.value?.products ?? []).filter(row => !productCategory.value || row.category === productCategory.value))
const from = ref(businessDate())
const to = ref(from.value)
const cashDialog = ref<HTMLDialogElement>()
const kind = ref<typeof cashKinds[number]>('addition')
const date = ref(businessDate())
const amount = ref('')
const reason = ref('')
const invoice = ref<number | null>(null)
let operation = ''
const chartMax = computed(() => Math.max(1, ...data.value?.trend.map(row => row.amount) ?? []))
const alerts = computed(() => data.value?.stock?.items.filter(item => item.active && item.available <= item.minimum) ?? [])
const activities: Record<string, MessageKey> = {
  'purchase.created': 'auditPurchase', 'purchase.cancelled': 'auditPurchaseCancel',
  'expense.created': 'auditExpense', 'expense.cancelled': 'auditExpenseCancel',
  'inventory.adjusted': 'auditInventory', 'invoice.cancelled': 'invoiceCancelled',
  'invoice.deleted': 'invoiceDeleted', 'cash.recorded': 'auditCash',
}
const label = (key: string) => t(key as MessageKey) ?? key
const showMoney = (minor: number | null) => minor == null ? t('unknownValue') : money(minor)
const invoiceStates = { paid: 'invoicePaid', cancelled: 'invoiceCancelled', deleted: 'invoiceDeleted' } as const
const cards = computed(() => {
  const d = data.value
  if (!d) return []
  return [
    { key: 'netSales', value: d.sales, icon: TrendingUp },
    { key: 'purchasesTotal', value: d.purchases, icon: ClipboardList },
    { key: 'expensesTotal', value: d.expenses, icon: Receipt },
    ...(allowed('reports.profit.read') ? [
      { key: 'cogs', value: d.unknownCosts ? null : d.knownCogs, icon: Boxes },
      { key: 'grossProfit', value: d.grossProfit, icon: Activity },
      { key: 'netProfit', value: d.netProfit, icon: Coins },
    ] : []),
    ...(d.cash ? [
      { key: 'cashBalance', value: d.cash.expected, icon: Banknote },
      { key: 'cashFlow', value: d.cash.net, icon: CreditCard },
    ] : []),
  ] as const
})
function load() {
  return run(() => finance<Dashboard>({type: 'dashboard', from: from.value, to: to.value}), result => { data.value = result })
}
function setDate(start: string, end: string) { from.value = start; to.value = end; void load() }
function openCash() {
  kind.value = 'addition'
  date.value = businessDate()
  amount.value = ''
  reason.value = ''
  invoice.value = null
  operation = crypto.randomUUID()
  error.value = undefined
  cashDialog.value?.showModal()
}
async function recordCash() {
  let saved = false
  await run(() => finance({type: 'cash', id: operation, date: date.value, kind: kind.value,
    amount: kind.value === 'refund' ? 0 : parseMinor(amount.value) ?? -1, invoice: invoice.value, reason: reason.value}),
  () => { saved = true; cashDialog.value?.close() })
  if (saved) await load()
}
function download() {
  const d = data.value
  if (!d) return
  let rows: (string | number | null | undefined)[][]
  switch (tab.value) {
    case 'salesReport':
      rows = [[t('dateFrom'), from.value, t('dateTo'), to.value], [t('netSales'), d.sales / 100],
        [t('dateShop'), t('shopTotal')], ...d.trend.map(row => [row.label, row.amount / 100])]
      break
    case 'profitReport':
      rows = [[t('dateFrom'), from.value, t('dateTo'), to.value], ...cards.value.map(card => [label(card.key), card.value == null ? t('unknownValue') : card.value / 100])]
      break
    case 'productResults':
      rows = [[t('productName'), t('baseUnit'), t('unitsSold'), t('revenue'), t('cogs')],
        ...rankedProducts.value.map(row => [displayName(row), t(row.unit === 'gram' ? 'g' : 'each'), row.quantity, row.amount / 100, row.cost == null ? t('unknownValue') : row.cost / 100])]
      break
    case 'cashMovement':
      rows = [[t('dateShop'), t('movementKind'), t('shopTotal')], ...d.cash?.movements.map(row => [row.date, label(row.kind), row.amount / 100]) ?? []]
      break
    default:
      rows = [[t('stockItem'), t('baseUnit'), t('stockPhysical'), t('stockReserved'), t('stockAvailable')],
        ...(tab.value === 'lowStockReport' ? alerts.value : d.stock?.items ?? []).map(row => [displayName(row), t(row.unit), row.physical, row.reserved, row.available])]
  }
  void run(() => exportCsv('mk-coffee-' + tab.value + '.csv', rows), () => {})
}
onMounted(load)
</script>

<template>
  <section class="pos-workspace">
    <div v-if="report" class="pos-heading"><h1 class="pos-title">{{ t('reports') }}</h1>
      <button v-if="data" class="ui-button px-3" @click="download">{{ t('exportCsv') }}</button>
    </div>
    <DateFilter @change="setDate" />
    <nav v-if="report" class="pos-tools" :aria-label="t('reports')">
      <button v-for="choice in choices.filter(choice => (choice !== 'profitReport' || allowed('reports.profit.read')) &&
        (choice !== 'cashMovement' || allowed('cash.manage')) &&
        (!['inventory','lowStockReport'].includes(choice) || allowed('inventory.read')))" :key="choice"
        type="button" :class="tab === choice ? 'ui-primary' : 'ui-button'" class="px-3" :aria-pressed="tab === choice" @click="tab = choice">{{ t(choice) }}</button>
      <RouterLink v-if="allowed('purchases.read')" to="/purchases" class="ui-button px-3">{{ t('purchases') }}</RouterLink>
      <RouterLink v-if="allowed('expenses.read')" to="/expenses" class="ui-button px-3">{{ t('expenses') }}</RouterLink>
    </nav>
    <p v-if="busy" role="status">{{ t('working') }}</p>
    <div v-if="error" class="surface p-3" role="alert">{{ t(error) }} <button class="ui-button px-3" @click="load">{{ t('retry') }}</button></div>
    <template v-if="data">
      <div v-if="!report || ['salesReport', 'profitReport'].includes(tab)" class="shop-kpis">
        <article v-for="card in cards" :key="card.key" class="surface shop-kpi">
          <span class="module-icon"><component :is="card.icon" :size="20" aria-hidden="true" /></span>
          <h2>{{ label(card.key) }}</h2><strong :class="card.value != null && card.value < 0 ? 'text-mk-red' : ''"><bdi>{{ showMoney(card.value) }}</bdi></strong>
          <small v-if="card.key === 'netSales' && data.previousSales > 0">{{ t('pastComparison') }} · <bdi>{{ money(data.previousSales) }}</bdi> · <bdi :class="data.sales >= data.previousSales ? 'text-mk-green' : 'text-mk-red'">{{ Math.round((data.sales - data.previousSales) / data.previousSales * 100) }}%</bdi></small>
        </article>
      </div>
      <p v-if="(!report || tab === 'profitReport') && (data.unknownCosts || data.unknownLosses)" class="surface p-3">{{ t('unknownCosts') }}</p>
      <div v-if="!report || tab === 'salesReport'" class="shop-panels">
        <article class="surface dashboard-panel">
          <h2 class="panel-heading"><Activity :size="19" aria-hidden="true" />{{ t('salesTrend') }}</h2>
          <p v-if="!data.trend.length">{{ t('noRecords') }}</p>
          <ol v-else class="shop-chart">
            <li v-for="point in data.trend" :key="point.label"><bdi>{{ point.label }}</bdi>
              <progress :value="Math.max(0, point.amount)" :max="chartMax" :aria-label="point.label" /><bdi>{{ money(point.amount) }}</bdi></li>
          </ol>
        </article>
        <article class="surface dashboard-panel">
          <h2 class="panel-heading">{{ t('salesOverview') }}</h2>
          <dl class="shop-stat-list">
            <div><dt>{{ t('grossSales') }}</dt><dd><bdi>{{ money(data.gross) }}</bdi></dd></div>
            <div><dt>{{ t('completedCount') }}</dt><dd>{{ data.count }}</dd></div>
            <div><dt>{{ t('averageInvoice') }}</dt><dd><bdi>{{ money(data.averageInvoice ?? 0) }}</bdi></dd></div>
            <div><dt>{{ t('discount') }}</dt><dd><bdi>{{ money(data.discounts) }}</bdi></dd></div>
            <div><dt>{{ t('cancelledTotals') }}</dt><dd><bdi>{{ money(data.cancelled) }}</bdi></dd></div>
            <div v-if="data.deleted !== null"><dt>{{ t('deletedTotals') }}</dt><dd><bdi>{{ money(data.deleted) }}</bdi></dd></div>
            <div v-for="item in [...data.methods, ...data.modes]" :key="item.label"><dt>{{ label(item.label) }}</dt><dd><bdi>{{ money(item.amount) }}</bdi></dd></div>
          </dl>
        </article>
      </div>
      <div v-if="!report" class="shop-panels">
        <article class="surface dashboard-panel">
          <h2 class="panel-heading">{{ t('liveShop') }}</h2>
          <dl class="shop-stat-list">
            <div><dt>{{ t('available') }}</dt><dd>{{ data.shop.available }}</dd></div>
            <div><dt>{{ t('occupied') }}</dt><dd>{{ data.shop.occupied }}</dd></div>
            <div><dt>{{ t('takeaway') }} · {{ t('openOrders') }}</dt><dd>{{ data.shop.takeaway }}</dd></div>
            <div><dt>{{ t('unpaidTotal') }}</dt><dd><bdi>{{ money(data.unpaid ?? 0) }}</bdi></dd></div>
          </dl>
          <RouterLink v-if="allowed('tables.manage')" to="/tables" class="ui-button px-3">{{ t('tables') }}</RouterLink>
        </article>
        <article v-if="data.stock" class="surface dashboard-panel">
          <h2 class="panel-heading"><Boxes :size="19" aria-hidden="true" />{{ t('inventoryAlerts') }}</h2>
          <dl class="shop-stat-list">
            <div><dt>{{ t('inventoryCount') }}</dt><dd>{{ data.stock.items.length }}</dd></div>
            <div v-if="allowed('reports.profit.read')"><dt>{{ t('inventoryWorth') }}</dt><dd><bdi>{{ showMoney(data.stockValue) }}</bdi></dd></div>
          </dl>
          <p v-if="!alerts.length">{{ t('stockNone') }}</p>
          <ul v-else class="shop-stat-list">
            <li v-for="item in alerts.slice(0, 5)" :key="item.id"><RouterLink :to="{path:'/inventory',query:{product:item.id}}" class="ui-button px-3 w-full">
              {{ displayName(item) }} · {{ item.available }} {{ t(item.unit) }}</RouterLink></li>
          </ul>
          <dl class="shop-stat-list">
            <div v-for="(group, index) in data.stockCategories" :key="index">
              <dt>{{ group.name ? displayName({name: group.name, translated: group.translated}) : t('uncategorized') }}</dt>
              <dd>{{ group.available }} / {{ group.physical }} {{ t(group.unit) }}</dd>
            </div>
          </dl>
          <RouterLink :to="{path:'/inventory',query:{low:'1'}}" class="ui-button px-3">{{ t('lowStockReport') }} · {{ alerts.length }}</RouterLink>
        </article>
      </div>
      <article v-if="data.waste !== null && report && tab === 'profitReport'" class="surface dashboard-panel">
        <dl class="shop-stat-list">
          <div><dt>{{ t('wasteCost') }}</dt><dd><bdi>{{ money(data.waste) }}</bdi></dd></div>
          <div><dt>{{ t('unrecovered') }}</dt><dd><bdi>{{ money(data.unrecovered ?? 0) }}</bdi></dd></div>
        </dl>
      </article>
      <article v-if="data.cash && (!report || tab === 'cashMovement')" class="surface dashboard-panel">
        <div class="pos-heading"><h2 class="panel-heading"><Banknote :size="19" aria-hidden="true" />{{ t('cashRegister') }}</h2>
          <button v-if="allowed('cash.manage')" class="ui-primary px-3" @click="openCash">{{ t('cashRecord') }}</button></div>
        <dl class="shop-stat-list">
          <div><dt>{{ t('openingCash') }}</dt><dd><bdi>{{ money(data.cash.opening) }}</bdi></dd></div>
          <div><dt>{{ t('incomingCash') }}</dt><dd><bdi>{{ money(data.cash.received) }}</bdi></dd></div>
          <div><dt>{{ t('outgoingCash') }}</dt><dd><bdi>{{ money(data.cash.paid) }}</bdi></dd></div>
          <div><dt>{{ t('cashBalance') }}</dt><dd><bdi>{{ money(data.cash.expected) }}</bdi></dd></div>
          <div v-if="data.cash.actual !== null"><dt>{{ t('countedCash') }}</dt><dd><bdi>{{ money(data.cash.actual) }}</bdi></dd></div>
          <div v-if="data.cash.difference !== null"><dt>{{ t('cashDifference') }}</dt><dd><bdi>{{ money(data.cash.difference) }}</bdi></dd></div>
        </dl>
        <ul v-if="report" class="shop-stat-list"><li v-for="row in data.cash.movements" :key="row.date + row.kind">
          {{ row.date }} · {{ label(row.kind) }} · <bdi>{{ money(row.amount) }}</bdi>
        </li></ul>
      </article>
      <article v-if="!report || tab === 'productResults'" class="surface dashboard-panel">
        <h2 class="panel-heading">{{ t('productResults') }}</h2>
        <label v-if="productCategories.length" class="grid gap-1 mb-3 max-w-xs">{{ t('category') }}
          <select v-model="productCategory" class="pos-input"><option value="">{{ t('allCategories') }}</option>
            <option v-for="entry in productCategories" :key="entry">{{ entry }}</option>
          </select>
        </label>
        <p v-if="!rankedProducts.length">{{ t('noRecords') }}</p>
        <div v-else class="shop-table">
          <table><thead><tr><th>{{ t('productName') }}</th><th>{{ t('category') }}</th><th>{{ t('unitsSold') }}</th>
            <th>{{ t('revenue') }}</th><template v-if="allowed('reports.profit.read')"><th>{{ t('cogs') }}</th><th>{{ t('productProfit') }}</th></template></tr></thead>
            <tbody><tr v-for="(row, index) in (report ? rankedProducts : rankedProducts.slice(0,6))" :key="index">
              <td>{{ displayName(row) }}</td><td>{{ row.category }}</td><td>{{ row.quantity }} {{ t(row.unit === 'gram' ? 'g' : 'each') }}</td>
              <td><bdi>{{ money(row.amount) }}</bdi></td><template v-if="allowed('reports.profit.read')"><td><bdi>{{ showMoney(row.cost) }}</bdi></td><td><bdi>{{ showMoney(row.profit) }}</bdi></td></template>
            </tr></tbody></table>
        </div>
      </article>
      <article v-if="(!report || tab === 'productResults') && data.salesCategories?.length" class="surface dashboard-panel">
        <h2 class="panel-heading">{{ t('salesByCategory') }}</h2>
        <dl class="shop-stat-list">
          <div v-for="entry in data.salesCategories" :key="entry.label"><dt>{{ entry.label || t('uncategorized') }}</dt><dd><bdi>{{ money(entry.amount) }}</bdi></dd></div>
        </dl>
      </article>
      <article v-if="!report && data.activity?.some(entry => activities[entry.action])" class="surface dashboard-panel">
        <h2 class="panel-heading">{{ t('recentActivity') }}</h2>
        <ul class="shop-stat-list"><template v-for="(entry, index) in data.activity" :key="index">
          <li v-if="activities[entry.action]">{{ t(activities[entry.action]!) }} · {{ timestamp(entry.date) }}</li>
        </template></ul>
      </article>
      <article v-if="report && data.stock && ['inventory', 'lowStockReport'].includes(tab)" class="surface dashboard-panel">
        <h2 class="panel-heading">{{ t('liveStock') }}</h2>
        <p v-if="allowed('reports.profit.read')">{{ t('inventoryWorth') }} · <bdi>{{ showMoney(data.stockValue) }}</bdi></p>
        <div class="shop-table">
          <table><thead><tr><th>{{ t('stockItem') }}</th><th>{{ t('stockPhysical') }}</th><th>{{ t('stockReserved') }}</th><th>{{ t('stockAvailable') }}</th><th>{{ t('minimumStock') }}</th></tr></thead>
            <tbody><tr v-for="item in (tab === 'lowStockReport' ? alerts : data.stock.items)" :key="item.id">
              <td><RouterLink :to="{path:'/inventory',query:{product:item.id}}" class="ui-button px-3">{{ displayName(item) }}</RouterLink></td>
              <td>{{ item.physical }} {{ t(item.unit) }}</td><td>{{ item.reserved }}</td><td>{{ item.available }}</td><td>{{ item.minimum }}</td>
            </tr></tbody></table>
        </div>
      </article>
      <article v-if="!report && allowed('invoices.read')" class="surface dashboard-panel">
        <h2 class="panel-heading">{{ t('recentInvoices') }}</h2>
        <p v-if="!data.recent.length">{{ t('noRecords') }}</p>
        <ul v-else class="shop-stat-list">
          <li v-for="row in data.recent" :key="row.number"><RouterLink :to="{path:'/invoices',query:{number:row.number,deleted:row.status === 'deleted' ? '1' : undefined}}" class="quick-link">
            <bdi>#{{ row.number }}</bdi> · {{ timestamp(row.date) }} · {{ t(invoiceStates[row.status]) }} · <bdi>{{ money(row.amount) }}</bdi>
          </RouterLink></li>
        </ul>
      </article>
    </template>
    <dialog ref="cashDialog" class="surface table-dialog" :aria-label="t('cashRecord')">
      <form class="pos-form" @submit.prevent="recordCash">
        <label>{{ t('dateShop') }}<input v-model="date" required type="date" class="pos-input" /></label>
        <label>{{ t('movementKind') }}<select v-model="kind" class="pos-input">
          <option v-for="option in cashKinds" :key="option" :value="option">{{ t(option) }}</option>
        </select></label>
        <template v-if="kind === 'refund'">
          <p>{{ t('cashReturnConfirm') }}</p>
          <label>{{ t('invoiceNumber') }}<input v-model.number="invoice" type="number" min="1" required class="pos-input" /></label>
        </template>
        <label v-else>{{ t('shopTotal') }}<input v-model="amount" inputmode="decimal" required class="pos-input" /></label>
        <label>{{ t('cancelDeleteReason') }}<input v-model="reason" required maxlength="300" class="pos-input" /></label>
        <p v-if="error" role="alert">{{ t(error) }}</p>
        <div class="pos-tools"><button class="ui-primary px-3" :disabled="busy">{{ t('save') }}</button>
          <button type="button" class="ui-button px-3" @click="cashDialog?.close()">{{ t('dismiss') }}</button></div>
      </form>
    </dialog>
  </section>
</template>
