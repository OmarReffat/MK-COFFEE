<script setup lang="ts">
import { Boxes } from '@lucide/vue'
import { computed, inject, onMounted, ref } from 'vue'
import { useRoute } from 'vue-router'
import { canAccess } from '../auth/permissions'
import { stockAction } from '../inventory/transport'
import type { Balance, Movement, MovementKind } from '../inventory/transport'
import { t } from '../localization'
import type { MessageKey } from '../localization'
import { timestamp } from '../pos/transport'
import { useRequest } from '../pos/useRequest'

const route = useRoute()
const allowed = inject(canAccess, () => false)
const { busy, error, run } = useRequest()
const balances = ref<Balance[]>()
const movements = ref<Movement[]>()
const selected = ref<Balance>()
const dialog = ref<HTMLDialogElement>()
const setBalance = ref(false)
const operationId = ref('')
const quantity = ref(0)
const reason = ref('')
const movementLabels: Record<MovementKind, MessageKey> = {
  opening: 'movementOpening', addition: 'movementAddition', adjustment: 'movementAdjustment',
  sale: 'movementSale', cancel_reversal: 'movementCancel', delete_reversal: 'movementDelete',
}
const unit = computed(() => selected.value ? stockUnit(selected.value) : '')
function stockUnit(row: Balance) {
  return row.productType === 'weight' ? t('gram') : row.measureLabel || t('each')
}
function detail(row: Balance) {
  selected.value = row
  movements.value = undefined
  void run(() => stockAction<Movement[]>({ type: 'movements', productId: row.productId }), result => { movements.value = result })
}
async function load() {
  await run(() => stockAction<Balance[]>({ type: 'read' }), result => { balances.value = result })
  const row = balances.value?.find(row => row.productId === route.query.product)
  if (row) detail(row)
}
function adjust() {
  if (!selected.value) return
  error.value = undefined
  quantity.value = 0
  reason.value = ''
  setBalance.value = false
  operationId.value = crypto.randomUUID()
  dialog.value?.showModal()
}
async function save() {
  const row = selected.value
  if (!row) return
  let updated: Balance | undefined
  await run(() => stockAction<Balance[]>({
    type: 'adjust', productId: row.productId, operationId: operationId.value, quantity: quantity.value,
    setBalance: setBalance.value, reason: reason.value,
  }), result => {
    balances.value = result
    updated = result.find(entry => entry.productId === row.productId)
    dialog.value?.close()
  })
  if (updated) detail(updated)
}
onMounted(() => void load())
</script>

<template>
  <section class="pos-workspace">
    <header class="pos-heading">
      <h1 class="pos-title"><Boxes :size="23" aria-hidden="true" />{{ t('inventory') }}</h1>
      <RouterLink v-if="allowed('products.read')" to="/beans" class="ui-button px-3">{{ t('beans') }}</RouterLink>
    </header>
    <p v-if="busy" role="status">{{ t('working') }}</p>
    <p v-if="error" role="alert" class="text-mk-red">{{ t(error) }}</p>
    <button v-if="error && !balances" class="ui-button w-fit px-3" type="button" @click="load">{{ t('retry') }}</button>
    <p v-if="balances && !balances.length" class="surface p-4 text-mk-muted">{{ t('stockNone') }}</p>
    <ul v-if="balances?.length" class="table-grid">
      <li v-for="row in balances" :key="row.productId" class="surface p-3">
        <button type="button" class="ui-button w-full px-3 font-bold" :disabled="busy" @click="detail(row)">{{ row.name }}</button>
        <dl class="grid gap-1 pt-2 text-sm">
          <div class="flex justify-between gap-2"><dt>{{ t('stockPhysical') }}</dt><dd>{{ row.onHand }} {{ stockUnit(row) }}</dd></div>
          <div class="flex justify-between gap-2"><dt>{{ t('stockReserved') }}</dt><dd>{{ row.reserved }} {{ stockUnit(row) }}</dd></div>
          <div class="flex justify-between gap-2" :class="row.available <= row.minimum ? 'text-mk-red' : 'text-mk-green'"><dt>{{ t('stockAvailable') }}</dt><dd>{{ row.available }} {{ stockUnit(row) }}</dd></div>
        </dl>
      </li>
    </ul>
    <section v-if="selected" class="surface pos-form">
      <div class="pos-heading">
        <h2 class="text-xl font-black">{{ selected.name }} · {{ t('stockMovements') }}</h2>
        <button v-if="allowed('inventory.adjust')" type="button" class="ui-primary px-3" :disabled="busy" @click="adjust">{{ t('stockManage') }}</button>
      </div>
      <p v-if="movements && !movements.length">{{ t('stockNoMovements') }}</p>
      <ol v-else-if="movements" class="divide-y divide-mk-line">
        <li v-for="movement in movements" :key="movement.id" class="py-2">
          <strong>{{ t(movementLabels[movement.kind]) }} · <bdi>{{ movement.quantity > 0 ? '+' : '' }}{{ movement.quantity }} {{ unit }}</bdi></strong>
          <div class="text-sm text-mk-muted"><bdi>{{ movement.previous }} → {{ movement.resulting }}</bdi> · {{ timestamp(movement.recordedAt) }} · {{ movement.actor }}</div>
          <p v-if="movement.kind === 'adjustment' || movement.kind === 'addition'">{{ movement.reason }}</p>
        </li>
      </ol>
    </section>
    <dialog ref="dialog" class="surface table-dialog" :aria-label="t('stockManage')">
      <form class="pos-form" @submit.prevent="save">
        <h2 class="text-xl font-black">{{ t('stockManage') }}</h2>
        <select v-model="setBalance" class="pos-input" :aria-label="t('stockManage')" :disabled="busy">
          <option :value="false">{{ t('stockAddition') }}</option><option :value="true">{{ t('stockAdjustment') }}</option>
        </select>
        <label>{{ t('quantity') }} · {{ unit }}<input v-model.number="quantity" type="number" min="0" max="1000000000" required class="pos-input" :disabled="busy" /></label>
        <label>{{ t('stockReason') }}<input v-model="reason" required maxlength="300" class="pos-input" :disabled="busy" /></label>
        <p v-if="error" role="alert" class="text-mk-red">{{ t(error) }}</p>
        <div class="pos-tools"><button class="ui-primary px-4" :disabled="busy">{{ t('save') }}</button><button type="button" class="ui-button px-4" :disabled="busy" @click="dialog?.close()">{{ t('dismiss') }}</button></div>
      </form>
    </dialog>
  </section>
</template>
