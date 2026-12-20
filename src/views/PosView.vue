<script setup lang="ts">
import { ClipboardList, Minus, Plus, ShoppingBag, ShoppingCart, Trash2 } from '@lucide/vue'
import { computed, inject, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { canAccess } from '../auth/permissions'
import OrderTotals from '../components/OrderTotals.vue'
import ProductTile from '../components/ProductTile.vue'
import { t } from '../localization'
import { catalogAction, minorInput, money, parseMinor, parseWeight, posAction, productName } from '../pos/transport'
import type { Catalog, DiscountKind, Invoice, Line, Method, Order, OrderExtra, PosAction, Product } from '../pos/transport'
import { shop } from '../shop/transport'
import { useRequest } from '../pos/useRequest'
import type { CafeTable } from '../tables/transport'
import { requestTables, tableStatus } from '../tables/transport'

const route = useRoute()
const router = useRouter()
const allowed = inject(canAccess, () => false)
const { busy, error, run } = useRequest()
const catalog = ref<Catalog>()
const current = ref<Order | null>(null)
const loaded = ref(false)
const note = ref('')
const tableId = typeof route.query.table === 'string' ? route.query.table : null
const requestedOrder = typeof route.query.order === 'string' ? route.query.order : null
const draftId = crypto.randomUUID()
const tableName = ref('')
const activeTable = computed(() => current.value ? current.value.tableId : tableId)
const locationName = computed(() => current.value?.tableName ?? tableName.value)
const category = ref<string | null>(null)
const search = ref('')
const checkoutDialog = ref<HTMLDialogElement>()
const discountDialog = ref<HTMLDialogElement>()
const cancelDialog = ref<HTMLDialogElement>()
const extraDialog = ref<HTMLDialogElement>()
const fulfillmentDialog = ref<HTMLDialogElement>()
const extras = ref<OrderExtra[]>([])
const extraId = ref('')
const extraQuantity = ref(1)
const extrasCount = computed(() => current.value?.extras?.reduce((sum, extra) => sum + extra.quantity, 0) ?? 0)
const editingQuantity = computed(() => current.value?.extras?.find(extra => extra.id === extraId.value)?.quantity ?? 0)
const extraMaximum = computed(() => Math.max(0, 10 - extrasCount.value + editingQuantity.value))
const tableOptions = ref<CafeTable[]>([])
const nextTable = ref('')
const shortage = ref<string | null>(null)
const weightDialog = ref<HTMLDialogElement>()
const weighProduct = ref<Product>()
const weighLine = ref<Line>()
const inKilograms = ref(false)
const weightInput = ref('')
const quickWeights = [50, 100, 125, 250, 500, 1000]
const weight = computed(() => parseWeight(weightInput.value, inKilograms.value))
const reservedWeight = computed(() => weighLine.value?.quantity ?? 0)
const weightAvailable = computed(() => (weighProduct.value?.stock?.available ?? 0) + reservedWeight.value)
const weightPrice = computed(() => weighLine.value?.unitPriceMinor ?? weighProduct.value?.priceMinor ?? 0)
const weightTotal = computed(() => weight.value === null ? null : Number((BigInt(weight.value) * BigInt(weightPrice.value) + 500n) / 1000n))

function selectProduct(product: Product) {
  const line = current.value?.lines.find(line => line.productId === product.id)
  if (product.productType === 'weight') {
    if (busy.value) return
    error.value = undefined
    weighProduct.value = product
    weighLine.value = line
    inKilograms.value = false
    weightInput.value = line ? String(line.quantity) : ''
    weightDialog.value?.showModal()
    return
  }
  changeLine(product.id, (line?.quantity ?? 0) + 1)
}

function editWeight(line: Line) {
  const product = catalog.value?.products.find(product => product.id === line.productId)
  if (product) selectProduct(product)
}

function setWeight() {
  if (!weighProduct.value || weight.value === null) { error.value = 'invalidQuantity'; return }
  if (weight.value > weightAvailable.value) { error.value = 'insufficientStock'; return }
  changeLine(weighProduct.value.id, weight.value, () => weightDialog.value?.close())
}

const method = ref<Method | 'monthly'>('cash')
const monthlyUsers = ref<{id:string;name:string}[]>([])
const monthlyUser = ref('')
const costQuote = ref<number | null>(null)
const cash = ref('')
const discountKind = ref<DiscountKind>('none')
const discountValue = ref('')
const reason = ref('')
const methods = ['cash', 'card', 'electronic'] as const
const products = computed(() => (catalog.value?.products ?? []).filter(product =>
  (!category.value || product.categoryId === category.value)
  && [product.name, product.translatedName].some(name => name?.toLowerCase().includes(search.value.trim().toLowerCase())),
))
const cashChange = computed(() => {
  const received = parseMinor(cash.value)
  const due = current.value?.totals.totalMinor
  return received === null || due === undefined || received < due ? null : received - due
})

function load() {
  void run(async () => {
    const catalog = await catalogAction({ type: 'read' })
    const order = await posAction<Order | null>({ type: 'view', tableId, orderId: requestedOrder })
    const tables = tableId && !order ? await requestTables({ type: 'read' }) : []
    return { catalog, order, tableName: tables.find(table => table.id === tableId)?.name ?? '' }
  }, result => {
    catalog.value = result.catalog
    tableName.value = result.tableName
    current.value = result.order
    note.value = result.order?.note ?? ''
    loaded.value = true
  })
}

function changeLine(productId: string, quantity: number, done?: () => void) {
  if (!loaded.value) return
  const request: PosAction = {
    type: 'line', id: current.value?.id ?? draftId, tableId: activeTable.value,
    revision: current.value?.revision ?? 0, productId, quantity,
  }
  shortage.value = null
  void run(async () => {
    try {
      return await posAction<Order>(request)
    } catch (cause) {
      if (cause === 'insufficient_stock') {
        shortage.value = await posAction<string | null>({ ...request, type: 'availability' }).catch(() => null)
      }
      throw cause
    }
  }, order => {
    current.value = order
    done?.()
    if (!order.tableId && !requestedOrder) {
      void router.replace({ path: '/pos', query: { order: order.id } })
    } else {
      void catalogAction({ type: 'read' }).then(result => { catalog.value = result }).catch(() => {})
    }
  })
}

function editExtras() {
  extraId.value = ''
  extraQuantity.value = 1
  void run(() => posAction<OrderExtra[]>({ type: 'extra_options' }), value => {
    extras.value = value
    extraDialog.value?.showModal()
  })
}

function changeExtra(itemId: string, quantity: number) {
  const order = current.value
  if (!order) return
  if (quantity > 0 && quantity > extraMaximum.value) { error.value = 'extraLimit'; return }
  void run(() => posAction<Order>({ type: 'extra', id: order.id, revision: order.revision, itemId, quantity }),
    value => { current.value = value; extraDialog.value?.close() })
}

function editFulfillment() {
  nextTable.value = current.value?.tableId ?? ''
  void run(() => requestTables({ type: 'read' }), value => {
    tableOptions.value = value.filter(table => table.id === current.value?.tableId || tableStatus(table) === 'available')
    fulfillmentDialog.value?.showModal()
  })
}

function changeFulfillment() {
  const order = current.value
  if (!order) return
  void run(async () => {
    const fresh = await commitNote(order)
    return posAction<Order>({ type: 'fulfillment', id: fresh.id, revision: fresh.revision, tableId: nextTable.value || null })
  }, result => {
    current.value = result
    fulfillmentDialog.value?.close()
    void router.replace({ path: '/pos', query: { order: result.id } })
  })
}

async function commitNote(order: Order) {
  if (note.value.trim() === order.note) return order
  const updated = await posAction<Order>({ type: 'note', id: order.id, revision: order.revision, note: note.value })
  current.value = updated
  return updated
}

function save() {
  const order = current.value
  if (!order) return
  void run(() => commitNote(order), () => {
    void router.push({ path: order.tableId ? '/tables' : '/orders', query: { saved: '1' } })
  })
}

function openCheckout() {
  if (!current.value?.lines.length || busy.value) return
  error.value = undefined
  method.value = 'cash'
  cash.value = ''
  monthlyUser.value = ''
  costQuote.value = null
  void shop<{id:string;name:string}[]>({type:'monthly',request:{type:'eligible'}}).then(rows=>{monthlyUsers.value=rows}).catch(()=>{monthlyUsers.value=[]})
  checkoutDialog.value?.showModal()
}

function quote() {
  error.value = undefined
  costQuote.value = null
  const order = current.value
  if (method.value === 'monthly' && order) {
    void run(() => posAction<number>({type:'monthly_quote',id:order.id,revision:order.revision}),value=>{costQuote.value=value})
  }
}

function complete() {
  const order = current.value
  if (!order) return
  const received = method.value === 'cash' ? parseMinor(cash.value) : null
  if (method.value === 'cash' && received === null) {
    error.value = 'invalidPayment'
    return
  }
  void run(async () => {
    const fresh = await commitNote(order)
    if (method.value === 'monthly') return posAction<Invoice>({type:'monthly_checkout',id:fresh.id,revision:fresh.revision,userId:monthlyUser.value})
    return posAction<Invoice>({ type: 'checkout', id: fresh.id, revision: fresh.revision, method: method.value, receivedMinor: received })
  }, receipt => {
    checkoutDialog.value?.close()
    void router.push(receipt.method === 'monthly' ? {path:'/monthly',query:{user:monthlyUser.value}} : { path: '/invoices', query: { number: String(receipt.number) } })
  })
}

function openDiscount() {
  if (!current.value || busy.value) return
  error.value = undefined
  discountKind.value = current.value.discountKind
  discountValue.value = minorInput(current.value.discountValue)
  discountDialog.value?.showModal()
}

function applyDiscount() {
  const order = current.value
  if (!order) return
  const value = discountKind.value === 'none' ? 0 : parseMinor(discountValue.value)
  if (value === null) { error.value = 'invalidDiscount'; return }
  void run(() => posAction<Order>({ type: 'discount', id: order.id, revision: order.revision, kind: discountKind.value, value }), updated => {
    current.value = updated
    discountDialog.value?.close()
  })
}

function openCancel() {
  if (!current.value || busy.value) return
  error.value = undefined
  reason.value = ''
  cancelDialog.value?.showModal()
}

function cancelOrder() {
  const order = current.value
  if (!order) return
  void run(() => posAction<null>({ type: 'cancel', id: order.id, revision: order.revision, reason: reason.value }), () => {
    cancelDialog.value?.close()
    void router.push(order.tableId ? '/tables' : '/orders')
  })
}
onMounted(load)
</script>

<template>
  <section class="pos-workspace" :aria-busy="busy">
    <header class="pos-heading">
      <div>
        <h1 class="pos-title">{{ t('pos') }}</h1>
        <p class="text-sm font-bold text-mk-muted">{{ locationName || t('takeaway') }}</p>
      </div>
      <div class="pos-tools">
        <RouterLink class="ui-button gap-2 px-3" to="/tables">{{ t('selectTable') }}</RouterLink>
        <RouterLink class="ui-button gap-2 px-3" to="/pos"><ShoppingBag :size="17" aria-hidden="true" />{{ t('takeaway') }}</RouterLink>
        <RouterLink class="ui-button gap-2 px-3" to="/orders"><ClipboardList :size="17" aria-hidden="true" />{{ t('openOrders') }}</RouterLink>
      </div>
    </header>
    <p v-if="error" role="alert" class="surface p-3 text-mk-red">{{ t(error) }}<span v-if="error === 'insufficientStock' && shortage"> · {{ shortage }}</span></p>
    <button v-if="error && (!loaded || error === 'staleOrder' || error === 'occupiedTable')" type="button" class="ui-button w-fit px-3" @click="load">{{ t('retry') }}</button>
    <p v-if="!loaded && busy" role="status">{{ t('working') }}</p>
    <div v-if="loaded" class="pos-layout">
      <div class="grid min-w-0 content-start gap-3">
        <label class="grid gap-1 font-bold"><span>{{ t('searchProducts') }}</span>
          <input v-model="search" type="search" class="pos-input" />
        </label>
        <div class="pos-tools" :aria-label="t('catalogCategories')" role="group">
          <button type="button" class="pos-filter" :aria-pressed="category === null" @click="category = null">{{ t('allCategories') }}</button>
          <button v-for="item in catalog?.categories" :key="item.id" type="button" class="pos-filter" :aria-pressed="category === item.id" @click="category = item.id">{{ item.name }}</button>
        </div>
        <div v-if="products.length" class="pos-products">
          <ProductTile v-for="product in products" :key="product.id" :product="product"  :disabled="busy || (product.stock?.available === 0 && (product.productType !== 'weight' || !current?.lines.some(line => line.productId === product.id)))"
            @click="selectProduct(product)" />
        </div>
        <p v-else class="surface p-4 text-mk-muted">{{ t('noProducts') }}</p>
      </div>

      <div class="surface pos-order">
        <h2 class="pos-order-heading"><ShoppingCart :size="21" aria-hidden="true" />{{ t('currentOrder') }}</h2>
        <p v-if="!current?.lines.length" class="text-sm text-mk-muted">{{ t('noOrderItems') }}</p>
        <template v-if="current">
          <details open class="pos-line-details">
            <summary class="pos-line-summary">{{ t('displayOrder') }} · {{ current.lines.length }}</summary>
            <ul class="pos-lines">
              <li v-for="line in current.lines" :key="line.productId ?? line.name">
                <div class="min-w-0">
                  <strong class="block break-words"><bdi>{{ productName(line) }}</bdi></strong>
                  <span class="text-sm text-mk-muted"><bdi>{{ money(line.unitPriceMinor) }}</bdi> {{ line.measure === 'gram' ? t('perKg') : '' }}</span>
                  <strong class="block text-sm"><bdi>{{ money(line.totalMinor) }}</bdi></strong>
                </div>
                <div v-if="line.productId" class="pos-quantity">
                  <template v-if="line.measure === 'gram'">
                    <bdi>{{ line.quantity }} {{ t('gram') }}</bdi>
                    <button v-if="catalog?.products.some(product => product.id === line.productId)" type="button" class="ui-button px-2" :disabled="busy" @click="editWeight(line)">{{ t('updateWeight') }}</button>
                  </template>
                  <template v-else>
                  <button type="button" class="ui-button size-11" :aria-label="t('decreaseQuantity') + ' ' + productName(line)" :disabled="busy"
                    @click="changeLine(line.productId, line.quantity - 1)"><Minus :size="16" aria-hidden="true" /></button>
                  <bdi>{{ line.quantity }}</bdi>
                  <button type="button" class="ui-button size-11" :aria-label="t('increaseQuantity') + ' ' + productName(line)" :disabled="busy"
                    @click="changeLine(line.productId, line.quantity + 1)"><Plus :size="16" aria-hidden="true" /></button>
                  </template>
                  <button type="button" class="ui-button size-11 text-mk-red" :aria-label="t('removeItem') + ' ' + productName(line)" :disabled="busy"
                    @click="changeLine(line.productId, 0)"><Trash2 :size="16" aria-hidden="true" /></button>
                </div>
              </li>
            </ul>
          </details>
          <label class="grid gap-1 text-sm font-bold">{{ t('orderNote') }}<input v-model="note" class="pos-input" maxlength="300" :disabled="busy" /></label>
          <ul v-if="current.extras?.length" class="shop-stat-list">
            <li v-for="extra in current.extras" :key="extra.id" class="pos-tools">
              {{ extra.name }} · {{ extra.quantity }} {{ t(extra.unit) }} · {{ money((extra.unitPriceMinor ?? 0) * extra.quantity) }}
              <button type="button" class="ui-button px-3" :disabled="busy" @click="changeExtra(extra.id, 0)">{{ t('removeItem') }}</button>
            </li>
          </ul>
          <div class="pos-tools">
            <button v-if="current.lines.length" type="button" class="ui-button px-3" :disabled="busy" @click="editExtras">{{ t('extrasShop') }} · {{ extrasCount }}/10</button>
            <button v-if="allowed('tables.manage')" type="button" class="ui-button px-3" :disabled="busy" @click="editFulfillment">{{ t('changeFulfillment') }}</button>
          </div>
          <OrderTotals :totals="current.totals" />
          <div class="pos-tools">
            <button v-if="allowed('pos.sell')" class="ui-button px-3" type="button" :disabled="busy" @click="openDiscount">{{ t('applyDiscount') }}</button>
            <button v-if="allowed('pos.cancel')" class="ui-button px-3 text-mk-red" type="button" :disabled="busy" @click="openCancel">{{ t('cancelOrder') }}</button>
          </div>
          <div class="pos-tools">
            <button class="ui-button px-4" type="button" :disabled="busy" @click="save">{{ t('saveOrder') }}</button>
            <button class="ui-primary px-4" type="button" :disabled="busy || !current.lines.length" @click="openCheckout">{{ t('checkout') }}</button>
          </div>
        </template>
      </div>
    </div>

    <dialog ref="extraDialog" class="surface table-dialog" :aria-label="t('extrasShop')">
      <form class="pos-form" @submit.prevent="changeExtra(extraId, extraQuantity)">
        <p v-if="!extras.length">{{ t('noExtrasShop') }}</p>
        <label v-else>{{ t('stockItem') }}<select v-model="extraId" required class="pos-input"
          @change="extraQuantity = current?.extras?.find(extra => extra.id === extraId)?.quantity ?? 1">
          <option value="" disabled>{{ t('stockItem') }}</option>
          <option v-for="item in extras" :key="item.id" :value="item.id">{{ item.name }} · {{ t(item.unit) }} · {{ money(item.unitPriceMinor ?? 0) }}</option>
        </select></label>
        <label v-if="extras.length">{{ t('quantity') }}<input v-model.number="extraQuantity" required type="number" min="1" :max="extraMaximum" class="pos-input" /></label>
        <p>{{ t('extraLimit') }}</p>
        <p v-if="error" role="alert">{{ t(error) }}</p>
        <div class="pos-tools"><button v-if="extras.length" class="ui-primary px-3" :disabled="busy || !extraId || extraMaximum === 0">{{ t('save') }}</button>
          <button type="button" class="ui-button px-3" @click="extraDialog?.close()">{{ t('dismiss') }}</button></div>
      </form>
    </dialog>
    <dialog ref="fulfillmentDialog" class="surface table-dialog" :aria-label="t('changeFulfillment')">
      <form class="pos-form" @submit.prevent="changeFulfillment">
        <label>{{ t('changeFulfillment') }}<select v-model="nextTable" class="pos-input">
          <option value="">{{ t('takeaway') }}</option><option v-for="table in tableOptions" :key="table.id" :value="table.id">{{ table.name }}</option>
        </select></label>
        <p v-if="error" role="alert">{{ t(error) }}</p>
        <div class="pos-tools"><button class="ui-primary px-3" :disabled="busy">{{ t('save') }}</button>
          <button type="button" class="ui-button px-3" @click="fulfillmentDialog?.close()">{{ t('dismiss') }}</button></div>
      </form>
    </dialog>
    <dialog ref="weightDialog" class="surface table-dialog" aria-labelledby="weight-title">
      <form v-if="weighProduct" class="pos-form" @submit.prevent="setWeight">
        <h2 id="weight-title" class="text-xl font-black">{{ t('selectWeight') }} · {{ productName(weighProduct) }}</h2>
        <p>{{ t('stockAvailable') }} · <bdi>{{ weightAvailable }} {{ t('gram') }}</bdi> · <bdi>{{ money(weightPrice) }}</bdi> {{ t('perKg') }}</p>
        <div class="pos-tools">
          <button v-for="size in quickWeights" :key="size" type="button" class="pos-filter" :disabled="busy || size > weightAvailable"
            @click="inKilograms = false; weightInput = String(size); error = undefined">{{ size }} {{ t('gram') }}</button>
        </div>
        <div class="catalog-prices">
          <label>{{ t('weightEntry') }}<input v-model="weightInput" autofocus inputmode="decimal" dir="ltr" class="pos-input" :disabled="busy" @input="error = undefined" /></label>
          <label>{{ t('weightUnit') }}<select v-model="inKilograms" class="pos-input" :disabled="busy" @change="weightInput = ''; error = undefined">
            <option :value="false">{{ t('gram') }}</option><option :value="true">{{ t('kilogram') }}</option>
          </select></label>
        </div>
        <p v-if="weightTotal !== null" class="pos-total">{{ t('finalTotal') }} · <bdi>{{ money(weightTotal) }}</bdi></p>
        <p v-if="error" role="alert" class="text-mk-red">{{ t(error) }}</p>
        <div class="pos-tools">
          <button class="ui-primary px-4" :disabled="busy">{{ t(weighLine ? 'updateWeight' : 'addToOrder') }}</button>
          <button type="button" class="ui-button px-4" :disabled="busy" @click="weightDialog?.close()">{{ t('dismiss') }}</button>
        </div>
      </form>
    </dialog>
    <dialog ref="checkoutDialog" class="surface table-dialog" aria-labelledby="checkout-title">
      <form v-if="current" class="pos-form" @submit.prevent="complete">
        <h2 id="checkout-title" class="text-xl font-black">{{ t('checkout') }}</h2>
        <OrderTotals v-if="method !== 'monthly'" :totals="current.totals" />
        <button v-if="method !== 'monthly' && allowed('pos.sell')" type="button" class="ui-button px-3" :disabled="busy" @click="openDiscount">{{ t('applyDiscount') }}</button>
        <label class="grid gap-1 font-bold">{{ t('paymentMethod') }}
          <select v-model="method" class="pos-input" :disabled="busy" @change="quote"><option v-for="entry in methods" :key="entry" :value="entry">{{ t(entry) }}</option><option v-if="monthlyUsers.length" value="monthly">{{ t('monthly') }}</option></select>
        </label>
        <template v-if="method === 'monthly'">
          <label>{{ t('monthlyAccounts') }} <select v-model="monthlyUser" class="pos-input" required><option disabled value="">{{ t('monthlyAccounts') }}</option>
            <option v-for="user in monthlyUsers" :key="user.id" :value="user.id">{{ user.name }}</option></select></label>
          <p v-if="costQuote != null">{{ t('monthlyCostTotal') }} · <bdi>{{ money(costQuote) }}</bdi></p>
        </template>
        <label v-if="method === 'cash'" class="grid gap-1 font-bold">{{ t('cashReceived') }}
          <input v-model="cash" autofocus inputmode="decimal" class="pos-input" dir="ltr" :disabled="busy" @input="error = undefined" />
        </label>
        <p v-if="method === 'cash' && cashChange !== null" class="font-bold">{{ t('changeDue') }} <bdi>{{ money(cashChange) }}</bdi></p>
        <p v-if="error" role="alert" class="text-mk-red">{{ t(error) }}</p>
        <div class="pos-tools">
          <button type="submit" class="ui-primary px-4" :disabled="busy || (method === 'monthly' && (costQuote === null || !monthlyUser))">{{ t(method === 'monthly' ? 'monthlyCharge' : 'confirmPayment') }}</button>
          <button type="button" class="ui-button px-4" :disabled="busy" @click="checkoutDialog?.close()">{{ t('dismiss') }}</button>
        </div>
      </form>
    </dialog>
    <dialog ref="discountDialog" class="surface table-dialog" aria-labelledby="discount-title">
      <form class="pos-form" @submit.prevent="applyDiscount">
        <h2 id="discount-title" class="text-xl font-black">{{ t('applyDiscount') }}</h2>
        <label class="grid gap-1">{{ t('discount') }}
          <select v-model="discountKind" class="pos-input" :disabled="busy"><option value="none">{{ t('noDiscount') }}</option><option value="fixed">{{ t('fixed') }}</option><option value="percent">{{ t('percent') }}</option></select>
        </label>
        <label v-if="discountKind !== 'none'" class="grid gap-1">{{ t('discountValue') }}<input v-model="discountValue" inputmode="decimal" dir="ltr" class="pos-input" :disabled="busy" /></label>
        <p v-if="error" role="alert" class="text-mk-red">{{ t(error) }}</p>
        <div class="pos-tools"><button class="ui-primary px-4" :disabled="busy">{{ t('save') }}</button><button type="button" class="ui-button px-4" :disabled="busy" @click="discountDialog?.close()">{{ t('dismiss') }}</button></div>
      </form>
    </dialog>
    <dialog ref="cancelDialog" class="surface table-dialog" aria-labelledby="cancel-title">
      <form class="pos-form" @submit.prevent="cancelOrder">
        <h2 id="cancel-title" class="text-xl font-black">{{ t('cancelOrder') }}</h2>
        <p>{{ t('confirmOrderCancel') }}</p>
        <label class="grid gap-1">{{ t('cancelReason') }}<input v-model="reason" maxlength="300" required class="pos-input" :disabled="busy" /></label>
        <p v-if="error" role="alert" class="text-mk-red">{{ t(error) }}</p>
        <div class="pos-tools"><button class="ui-primary px-4" :disabled="busy">{{ t('cancelOrder') }}</button><button type="button" class="ui-button px-4" :disabled="busy" @click="cancelDialog?.close()">{{ t('dismiss') }}</button></div>
      </form>
    </dialog>
  </section>
</template>
