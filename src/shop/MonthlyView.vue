<script setup lang="ts">
import { inject, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { useRoute } from 'vue-router'
import { canAccess } from '../auth/permissions'
import { t } from '../localization'
import { money, parseMinor, timestamp } from '../pos/transport'
import type { Method } from '../pos/transport'
import { useRequest } from '../pos/useRequest'
import { businessDate, exportCsv, methods, shop } from './transport'

type User = {id: string; name: string; enabled: boolean; canCharge: boolean}
type Statement = {name:string; month:string; opening:number; consumption:number; payments:number; outstanding:number;
  lines:{number:number; date:string; status:string; name:string; quantity:number; measure:string; unitCost:number; cost:number}[];
  settlements:{id:string; date:string; amount:number; method:Method}[]}
const allowed = inject(canAccess, () => false)
const route = useRoute()
const { busy, error, run } = useRequest()
const users = ref<User[]>([])
const selection = ref(typeof route.query.user === 'string' ? route.query.user : '')
const month = ref(businessDate().slice(0,7))
const statement = ref<Statement>()
const statementUser = ref<string|null>(null)
const amount = ref('')
const method = ref<Method>('cash')
let settlementId = crypto.randomUUID()
const enabled = ref(false)
const canCharge = ref(false)
const monthly = <T>(request: Record<string,unknown>) => shop<T>({type:'monthly',request})
function load() {
  const userId = allowed('cash.manage') ? selection.value || null : null
  const record = users.value.find(user => user.id === userId)
  enabled.value = record?.enabled ?? false
  canCharge.value = record?.canCharge ?? false
  void run(() => monthly<Statement>({type:'statement',month:month.value,userId}),value=> {statement.value=value;statementUser.value=userId})
}
async function changeSettings() {
  await run(() => monthly({type:'enable', userId:selection.value,enabled:enabled.value,canCharge:canCharge.value}),()=>{
    const user=users.value.find(entry=>entry.id===selection.value)
    if(user){user.enabled=enabled.value;user.canCharge=canCharge.value}
  })
}
async function settle() {
  const minor=parseMinor(amount.value)
  if (!minor) {error.value='invalidPayment';return}
  let saved=false
  await run(() => monthly({type:'settle',id:settlementId,userId:selection.value,amount:minor,method:method.value}),()=>{
    amount.value='';settlementId=crypto.randomUUID();saved=true
  })
  if(saved) load()
}
function csv() {
  const d=statement.value
  if(!d)return
  void run(()=>exportCsv('mk-coffee-monthly.csv',[
    [d.name,d.month], [t('monthlyOpening'),d.opening/100],[t('monthlyConsumption'),d.consumption/100],
    [t('monthlyPayments'),d.payments/100],[t('monthlyOutstanding'),d.outstanding/100],
    [t('invoiceNumber'),t('dateShop'),t('invoiceStatus'),t('productName'),t('quantity'),t('cost'),t('shopTotal')],
    ...d.lines.map(row=>[row.number,row.date,row.status,row.name,row.quantity,row.unitCost/100,row.cost/100]),
    [t('dateShop'),t('paymentMethod'),t('shopTotal')],...d.settlements.map(row=>[row.date,t(row.method),row.amount/100]),
  ]),()=>{})
}
function print() {
  if (!statement.value) return
  const month = statement.value.month
  void run(() => invoke('print_monthly_statement', {month,userId:statementUser.value}),()=>{})
}
onMounted(async()=>{
  if(allowed('cash.manage')) await run(()=>monthly<User[]>({type:'users'}),result=>{users.value=result})
  load()
})
</script>
<template>
  <section class="pos-workspace monthly-statement">
    <header class="pos-heading"><h1 class="pos-title">{{ t('monthlyAccounts') }}</h1></header>
    <form class="surface pos-form shop-fields monthly-controls" @submit.prevent="load">
      <label v-if="allowed('cash.manage')">{{ t('displayName') }} <select v-model="selection" @change="load" class="pos-input">
        <option value="">{{ t('monthlyOwn') }}</option><option v-for="user in users" :key="user.id" :value="user.id">{{ user.name }}</option>
      </select></label>
      <label>{{ t('dateShop') }} <input v-model="month" required type="month" class="pos-input" /></label>
      <button class="ui-primary px-3" :disabled="busy">{{ t('applyShop') }}</button>
    </form>
    <div v-if="selection && allowed('cash.manage')" class="surface pos-form pos-tools monthly-controls">
      <label><input type="checkbox" v-model="enabled" /> {{ t('monthlyEnabled') }}</label>
      <label><input type="checkbox" v-model="canCharge" /> {{ t('monthlyAuthorize') }}</label>
      <button type="button" class="ui-button px-3" :disabled="busy" @click="changeSettings">{{ t('save') }}</button>
    </div>
    <p v-if="error" role="alert" class="text-mk-red">{{ t(error) }}</p>
    <div v-if="statement" class="surface pos-form">
      <h2>{{ statement.name }} · <bdi>{{ statement.month }}</bdi></h2>
      <dl class="shop-stat-list">
        <div><dt>{{ t('monthlyOpening') }}</dt><dd>{{ money(statement.opening) }}</dd></div>
        <div><dt>{{ t('monthlyConsumption') }}</dt><dd>{{ money(statement.consumption) }}</dd></div>
        <div><dt>{{ t('monthlyPayments') }}</dt><dd>{{ money(statement.payments) }}</dd></div>
        <div><dt>{{ t('monthlyOutstanding') }}</dt><dd>{{ money(statement.outstanding) }}</dd></div>
      </dl>
      <div class="shop-table"><table><thead><tr><th>{{ t('dateShop') }}</th><th>{{ t('productName') }}</th><th>{{ t('quantity') }}</th><th>{{ t('cost') }}</th><th>{{ t('shopTotal') }}</th></tr></thead>
        <tbody><tr v-for="(row,index) in statement.lines" :key="index">
          <td>{{ timestamp(row.date) }}</td><td>{{ row.name }} · #{{ row.number }} <span v-if="row.status!=='paid'">({{ t('cancelledShop') }})</span>
            <RouterLink v-if="allowed('cash.manage') && row.status!=='deleted'" class="ui-button px-2 monthly-controls" :to="{path:'/invoices',query:{number:row.number}}">{{ t('invoiceHistory') }}</RouterLink></td>
          <td>{{ row.quantity }} {{ t(row.measure==='gram' ? 'gram' : 'each') }}</td><td>{{ money(row.unitCost) }} {{ row.measure==='gram' ? t('perKg') : '' }}</td><td>{{ money(row.cost) }}</td>
        </tr></tbody></table></div>
      <ul class="shop-stat-list"><li v-for="row in statement.settlements" :key="row.id">{{ timestamp(row.date) }} · {{ t(row.method) }} · {{ money(row.amount) }}</li></ul>
      <div class="pos-tools monthly-controls"><button class="ui-button px-3" @click="print">{{ t('printReceipt') }}</button><button class="ui-button px-3" @click="csv">{{ t('exportCsv') }}</button></div>
    </div>
    <form v-if="selection && allowed('cash.manage')" class="surface pos-form shop-fields monthly-controls" @submit.prevent="settle">
      <label>{{ t('shopTotal') }} <input v-model="amount" inputmode="decimal" required class="pos-input" /></label>
      <label>{{ t('paymentMethod') }} <select v-model="method" class="pos-input"><option v-for="entry in methods" :key="entry" :value="entry">{{ t(entry) }}</option></select></label>
      <button class="ui-primary px-3" :disabled="busy">{{ t('monthlySettle') }}</button>
    </form>
  </section>
</template>
