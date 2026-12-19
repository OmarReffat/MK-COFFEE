<script setup lang="ts">
import { Boxes } from '@lucide/vue'
import { computed, inject, onMounted, ref } from 'vue'
import { useRoute } from 'vue-router'
import { canAccess } from '../auth/permissions'
import { t } from '../localization'
import type { MessageKey } from '../localization'
import { minorInput, money, parseMinor, timestamp } from '../pos/transport'
import { useRequest } from '../pos/useRequest'
import ArchiveButton from '../shop/ArchiveButton.vue'
import CategoryEditor from '../shop/CategoryEditor.vue'
import { adjustmentKinds, displayName, exportCsv, shop, units } from '../shop/transport'
import type { Inventory, Item, Movement } from '../shop/transport'

const route = useRoute()
const allowed = inject(canAccess, () => false)
const { busy, error, run } = useRequest()
const data = ref<Inventory>()
const search = ref('')
const category = ref('')
const adjusting = computed(() => route.query.adjust === '1' && allowed('inventory.adjust'))
const low = ref(route.query.low === '1')
const selected = ref<Item>()
const moves = ref<Movement[]>()
const editor = ref<HTMLDialogElement>()
const adjustment = ref<HTMLDialogElement>()
const edit = ref(blank())
const extraEligible = computed(() => !(['g', 'ml'] as string[]).includes(edit.value.unit))
const visibleKinds = computed(() => adjustmentKinds.filter(option => option !== 'waste' || allowed('cash.manage')))
const amount = ref(0)
const kind = ref<typeof adjustmentKinds[number]>('addition')
const deduction = computed(() => ['damage', 'expired', 'waste'].includes(kind.value))
const reason = ref('')
let operation = ''

function blank() {
  return { id: null as string | null, name: '', translated: '', unit: 'each' as Item['unit'], categoryId: '',
    notes: '', opening: 0, minimum: 0, packageSize: 1, active: true, optionalExtra: false, extraPrice: '0.00' }
}

const items = computed(() => data.value?.items.filter(item => (!low.value || (item.active && item.available <= item.minimum))
  && (!category.value || item.categoryId === category.value)
  && [item.name, item.translated].some(name => name?.toLowerCase().includes(search.value.trim().toLowerCase()))) ?? [])
const cat = (id: string | null) => data.value?.categories.find(row => row.id === id)
const title = (key: string) => t(key as MessageKey)
const status = (row: Item) => !row.active ? 'disabled' : row.available === 0 ? 'stockEmpty' : row.available <= row.minimum ? 'stockLow' : 'stockAvailable'

function getMoves(item: Item, autoAdjust: boolean | 'damage' = false) {
  selected.value = item
  moves.value = undefined
  void run(() => shop<Movement[]>({type: 'movements', id: item.id}), value => { moves.value = value; if (autoAdjust) adjust(autoAdjust === 'damage' ? 'damage' : 'addition') })
}
async function load() {
  await run(() => shop<Inventory>({type: 'inventory'}), value => { data.value = value })
  const key = route.query.product
  const item = data.value?.items.find(row => row.id === key || row.productId === key)
  if (item) getMoves(item, route.query.adjust === 'damage' && allowed('inventory.adjust') && item.available > 0 ? 'damage' : false)
}
function editItem(item?: Item) {
  edit.value = item ? { id: item.id, name: item.name, translated: item.translated ?? '', unit: item.unit, categoryId: item.categoryId ?? '',
    notes: item.notes, opening: 0, minimum: item.minimum, packageSize: item.packageSize, active: item.enabled, optionalExtra: item.optionalExtra, extraPrice: minorInput(item.extraPriceMinor ?? 0) } : blank()
  error.value = undefined
  editor.value?.showModal()
}
function saveItem() {
  const { extraPrice, ...item } = edit.value
  const optionalExtra = item.optionalExtra && extraEligible.value
  const extraPriceMinor = optionalExtra ? parseMinor(extraPrice) : 0
  if (extraPriceMinor === null) { error.value = 'invalidStock'; return }
  void run(() => shop<Inventory>({type: 'save_item', item: {...item, optionalExtra, extraPriceMinor}}), value => { data.value = value; editor.value?.close() })
}
function adjust(type: typeof adjustmentKinds[number] = 'addition') {
  amount.value = 0
  kind.value = type
  reason.value = ''
  operation = crypto.randomUUID()
  error.value = undefined
  adjustment.value?.showModal()
}
async function saveAdjustment() {
  const item = selected.value
  if (!item) return
  let updated: Item | undefined
  await run(() => shop<Inventory>({type: 'adjust', id: item.id, operation, quantity: amount.value, kind: kind.value, reason: reason.value}), value => {
    data.value = value
    updated = value.items.find(row => row.id === item.id)
    adjustment.value?.close()
  })
  if (updated) getMoves(updated)
}
function download() {
  void run(() => exportCsv('mk-coffee-inventory.csv', [[t('stockItem'), t('category'), t('baseUnit'), t('stockPhysical'), t('stockReserved'), t('stockAvailable'), t('minimumStock')],
    ...items.value.map(item => [displayName(item), cat(item.categoryId)?.name, t(item.unit), item.physical, item.reserved, item.available, item.minimum])]), () => {})
}
onMounted(load)
</script>

<template>
  <section class="pos-workspace">
    <header class="pos-heading"><h1 class="pos-title"><Boxes :size="23" aria-hidden="true" />{{ t('inventory') }}</h1>
      <div class="pos-tools">
        <RouterLink v-if="allowed('cash.manage')" to="/catalog-archive" class="ui-button px-3">{{ t('archiveTitle') }}</RouterLink>
        <button v-if="allowed('inventory.adjust')" class="ui-primary px-3" @click="editItem()">{{ t('newStockItem') }}</button>
        <RouterLink v-if="allowed('products.read')" to="/beans" class="ui-button px-3">{{ t('beans') }}</RouterLink>
        <button v-if="data" class="ui-button px-3" @click="download">{{ t('exportCsv') }}</button>
      </div>
    </header>
    <p v-if="busy" role="status">{{ t('working') }}</p>
    <p v-if="error" role="alert" class="text-mk-red">{{ t(error) }}</p>
    <button v-if="error && !data" class="ui-button px-3 w-fit" @click="load">{{ t('retry') }}</button>
    <template v-if="data">
      <p v-if="adjusting" class="surface p-3">{{ t('chooseStockAdjustment') }}</p>
      <CategoryEditor v-if="allowed('inventory.adjust')" :categories="data.categories" @saved="data.categories = $event" />
      <div class="surface pos-form shop-fields">
        <label>{{ t('searchStock') }}<input v-model="search" type="search" class="pos-input" /></label>
        <label>{{ t('category') }}<select v-model="category" class="pos-input">
          <option value="">{{ t('allCategories') }}</option>
          <option v-for="entry in data.categories" :key="entry.id" :value="entry.id">{{ displayName(entry) }}</option>
        </select></label>
        <label class="flex items-center gap-2"><input v-model="low" type="checkbox" />{{ t('lowStockReport') }}</label>
      </div>
      <p v-if="!items.length" class="surface p-4">{{ t('stockNone') }}</p>
      <ul v-else class="table-grid">
        <li v-for="row in items" :key="row.id" class="surface p-3">
          <button type="button" class="ui-button w-full px-3 font-bold" :disabled="busy" @click="getMoves(row, adjusting)">{{ displayName(row) }}</button>
          <p v-if="cat(row.categoryId)" class="text-sm py-2">{{ displayName(cat(row.categoryId)!) }}</p>
          <dl class="shop-stat-list">
            <div><dt>{{ t('stockPhysical') }}</dt><dd>{{ row.physical }} {{ t(row.unit) }}</dd></div>
            <div><dt>{{ t('stockReserved') }}</dt><dd>{{ row.reserved }} {{ t(row.unit) }}</dd></div>
            <div><dt>{{ t('stockAvailable') }}</dt><dd>{{ row.available }} {{ t(row.unit) }}</dd></div>
            <div><dt>{{ t('minimumStock') }}</dt><dd>{{ row.minimum }} {{ t(row.unit) }}</dd></div>
          </dl>
          <p class="text-sm font-bold" :class="status(row) === 'stockAvailable' ? 'text-mk-green' : 'text-mk-red'">{{ t(status(row)) }}</p>
          <button v-if="allowed('inventory.adjust') && row.available > 0" type="button" class="ui-button mt-2 px-3" :disabled="busy" @click="getMoves(row, 'damage')">{{ t('recordDamage') }}</button>
          <ArchiveButton v-if="allowed('cash.manage')" :id="row.id" :name="displayName(row)" inventory @deleted="selected = undefined; load()" />
          <button v-if="allowed('inventory.adjust')" class="ui-button mt-2 px-3" @click="editItem(row)">{{ t('edit') }}</button>
        </li>
      </ul>
    </template>
    <section v-if="selected" class="surface pos-form">
      <div class="pos-heading">
        <h2 class="text-xl font-black">{{ displayName(selected) }} · {{ t('stockMovements') }}</h2>
        <div class="pos-tools">
          <button v-if="allowed('inventory.adjust')" type="button" class="ui-primary px-4" :disabled="busy" @click="adjust()">{{ t('stockManage') }}</button>
          <button v-if="allowed('cash.manage') && selected.available > 0" type="button" class="ui-button px-4" :disabled="busy" @click="adjust('waste')">{{ t('recordWaste') }}</button>
          <RouterLink v-if="allowed('purchases.manage')" :to="{ path: '/purchases', query: { item: selected.id } }" class="ui-button px-3">{{ t('newPurchase') }}</RouterLink>
        </div>
      </div>
      <p>{{ t('averageCost') }} · {{ selected.averageCostMicro == null ? t('unknownValue') : money(selected.averageCostMicro / 1_000_000) }}</p>
      <p v-if="selected.notes">{{ selected.notes }}</p>
      <p v-if="moves && !moves.length">{{ t('stockNoMovements') }}</p>
      <ol v-else-if="moves" class="divide-y divide-mk-line">
        <li v-for="(move, index) in moves" :key="index" class="py-2">
          <strong>{{ title(move.kind) }} · <bdi>{{ move.quantity }} {{ t(selected.unit) }}</bdi></strong>
          <div><bdi>{{ move.previous }} → {{ move.resulting }}</bdi> · {{ timestamp(move.recordedAt) }} · {{ move.actor }}</div>
          <p>{{ move.reason }} <bdi v-if="move.cost !== null">· {{ money(move.cost) }}</bdi></p>
        </li>
      </ol>
    </section>
    <dialog ref="editor" class="surface table-dialog" :aria-label="t('stockItem')">
      <form class="pos-form" @submit.prevent="saveItem">
        <label>{{ t('stockItem') }}<input v-model="edit.name" required maxlength="120" class="pos-input" /></label>
        <label>{{ t('translatedName') }}<input v-model="edit.translated" maxlength="120" class="pos-input" /></label>
        <div class="shop-fields">
          <label>{{ t('category') }}<select v-model="edit.categoryId" required class="pos-input">
            <option disabled value="">{{ t('category') }}</option>
            <option v-for="entry in data?.categories.filter(c => c.active)" :key="entry.id" :value="entry.id">{{ displayName(entry) }}</option>
          </select></label>
          <label>{{ t('baseUnit') }}<select v-model="edit.unit" class="pos-input">
            <option v-for="unit in units" :key="unit" :value="unit">{{ t(unit) }}</option>
          </select></label>
          <label v-if="!edit.id">{{ t('openingQty') }}<input v-model.number="edit.opening" type="number" min="0" required class="pos-input" /></label>
          <label>{{ t('minimumStock') }}<input v-model.number="edit.minimum" type="number" min="0" required class="pos-input" /></label>
          <label>{{ t('packageSize') }}<input v-model.number="edit.packageSize" type="number" min="1" required class="pos-input" /></label>
        </div>
        <label>{{ t('notesShop') }}<textarea v-model="edit.notes" maxlength="500" class="pos-input" /></label>
        <label v-if="extraEligible"><input v-model="edit.optionalExtra" type="checkbox" /> {{ t('optionalExtra') }}</label>
        <label v-if="extraEligible && edit.optionalExtra">{{ t('extraUnitPrice') }}<input v-model="edit.extraPrice" inputmode="decimal" required class="pos-input" /></label>
        <label><input v-model="edit.active" type="checkbox" /> {{ t('active') }}</label>
        <p v-if="error" role="alert">{{ t(error) }}</p>
        <div class="pos-tools"><button class="ui-primary px-4" :disabled="busy">{{ t('save') }}</button><button type="button" class="ui-button px-4" @click="editor?.close()">{{ t('dismiss') }}</button></div>
      </form>
    </dialog>
    <dialog ref="adjustment" class="surface table-dialog" :aria-label="t('stockManage')">
      <form class="pos-form" @submit.prevent="saveAdjustment">
        <h2 v-if="selected" class="font-bold">{{ displayName(selected) }} · {{ t('stockAvailable') }} {{ selected.available }} {{ t(selected.unit) }}</h2>
        <label>{{ t('movementKind') }}<select v-model="kind" class="pos-input">
          <option v-for="option in visibleKinds" :key="option" :value="option">{{ t(option) }}</option>
        </select></label>
        <label>{{ t('quantity') }}<input v-model.number="amount" type="number" :min="kind === 'count' ? 0 : 1" :max="deduction ? selected?.available : undefined" required class="pos-input" /></label>
        <p v-if="deduction && selected && Number.isInteger(amount) && amount > 0 && amount <= selected.available">
          {{ t('afterDamage') }} {{ selected.available - amount }} {{ t(selected.unit) }}
        </p>
        <label>{{ t('stockReason') }}<input v-model="reason" required maxlength="300" class="pos-input" /></label>
        <p v-if="error" role="alert">{{ t(error) }}</p>
        <div class="pos-tools"><button class="ui-primary px-4" :disabled="busy">{{ t('save') }}</button><button type="button" class="ui-button px-4" @click="adjustment?.close()">{{ t('dismiss') }}</button></div>
      </form>
    </dialog>
  </section>
</template>
