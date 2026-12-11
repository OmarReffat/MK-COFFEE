<script setup lang="ts">
import { ref } from 'vue'
import { t } from '../localization'
import { useRequest } from '../pos/useRequest'
import { conditions, displayName, shop } from './transport'
import type { Ingredient, Inventory } from './transport'
const props = defineProps<{ productId: string }>()
const { busy, error, run } = useRequest()
const dialog = ref<HTMLDialogElement>()
const inventory = ref<Inventory>()
const lines = ref<Ingredient[]>([])
function open() {
  dialog.value?.showModal()
  inventory.value = undefined
  void run(() => shop<Inventory & {lines: Ingredient[]}>({ type: 'ingredients', productId: props.productId }), result => {
    inventory.value = result
    lines.value = result.lines
  })
}
function save() {
  void run(() => shop({ type: 'save_ingredients', productId: props.productId, lines: lines.value }), () => dialog.value?.close())
}
</script>
<template>
  <button type="button" class="ui-button w-fit px-3" @click="open">{{ t('ingredientsShop') }}</button>
  <dialog ref="dialog" class="surface table-dialog" :aria-label="t('ingredientsShop')">
    <form class="pos-form" @submit.prevent="save">
      <h2 class="text-xl font-black">{{ t('ingredientsShop') }}</h2>
      <p v-if="busy" role="status">{{ t('working') }}</p>
      <p v-if="error" role="alert" class="text-mk-red">{{ t(error) }}</p>
      <template v-if="inventory">
        <div v-for="(line, index) in lines" :key="index" class="shop-fields">
          <label>{{ t('stockItem') }}<select v-model="line.itemId" required class="pos-input">
            <option value="" disabled>{{ t('stockItem') }}</option>
            <option v-for="item in inventory.items.filter(item => item.productId !== productId && (item.active || item.id === line.itemId))" :key="item.id" :value="item.id">
              {{ displayName(item) }} · {{ t(item.unit) }}
            </option>
          </select></label>
          <label>{{ t('quantity') }}<input v-model.number="line.quantity" type="number" min="1" max="1000000" required class="pos-input" /></label>
          <label>{{ t('condition') }}<select v-model="line.condition" class="pos-input">
            <option v-for="condition in conditions" :key="condition" :value="condition">{{ t(condition) }}</option>
          </select></label>
          <button type="button" class="ui-button px-3" @click="lines.splice(index, 1)">{{ t('removeRow') }}</button>
        </div>
        <button type="button" class="ui-button px-3 w-fit" :disabled="busy || lines.length >= 50"
          @click="lines.push({itemId: '', quantity: 1, condition: 'always'})">{{ t('addIngredient') }}</button>
      </template>
      <div class="pos-tools">
        <button v-if="inventory" class="ui-primary px-3" :disabled="busy">{{ t('save') }}</button>
        <button type="button" class="ui-button px-3" @click="dialog?.close()">{{ t('dismiss') }}</button>
      </div>
    </form>
  </dialog>
</template>
