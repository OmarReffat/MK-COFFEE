<script setup lang="ts">
import { ref } from 'vue'
import { t } from '../localization'
import { businessDate } from './transport'
const emit = defineEmits<{ change: [from: string, to: string] }>()
const choices = ['todayShop', 'yesterdayShop', 'weekShop', 'monthShop', 'customShop'] as const
const selected = ref<typeof choices[number]>('todayShop')
const from = ref(businessDate())
const to = ref(from.value)

function setPeriod(choice: typeof choices[number]) {
  selected.value = choice
  if (choice === 'customShop') return
  const date = new Date()
  to.value = businessDate(date)
  if (choice === 'yesterdayShop') { date.setDate(date.getDate() - 1); to.value = businessDate(date) }
  if (choice === 'weekShop') date.setDate(date.getDate() - (date.getDay() + 1) % 7)
  if (choice === 'monthShop') date.setDate(1)
  from.value = businessDate(date)
  emit('change', from.value, to.value)
}
</script>

<template>
  <div class="surface pos-form">
    <div class="pos-tools" role="group" :aria-label="t('dashboardPeriod')">
      <button v-for="choice in choices" :key="choice" type="button" class="px-3" :class="choice === selected ? 'ui-primary' : 'ui-button'"
        :aria-pressed="choice === selected" @click="setPeriod(choice)">{{ t(choice) }}</button>
    </div>
    <form v-if="selected === 'customShop'" class="shop-fields" @submit.prevent="emit('change', from, to)">
      <label>{{ t('dateFrom') }}<input v-model="from" type="date" class="pos-input" required :max="to" /></label>
      <label>{{ t('dateTo') }}<input v-model="to" type="date" class="pos-input" required :min="from" /></label>
      <button class="ui-primary px-3">{{ t('applyShop') }}</button>
    </form>
  </div>
</template>
