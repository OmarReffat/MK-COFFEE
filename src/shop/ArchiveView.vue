<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { t } from '../localization'
import { useRequest } from '../pos/useRequest'
import { displayName, shop } from './transport'
import { money } from '../pos/transport'
import type { Inventory } from './transport'
type Dependency={name:string;condition:string;quantity:number|null}

type Entry={id:string;kind:string;name:string;reason:string;date:string}
const {busy,error,run}=useRequest()
const entries=ref<Entry[]>([])
const stock=ref<Inventory>()
const canonical=ref('')
const redundant=ref('')
const balance=ref<number|null>(null)
const reason=ref('')
const password=ref('')
const confirm=ref(false)
const selected=computed(()=>stock.value?.items.filter(item=>[canonical.value,redundant.value].includes(item.id)) ?? [])
const dependencies=ref<Record<string,Dependency[]>>({})
watch([canonical,redundant],async (ids,_,onCleanup)=>{
  let stale=false
  onCleanup(()=>{ stale=true })
  dependencies.value={}
  const rows=await Promise.all(ids.filter(Boolean).map(async id=>[id,
    await shop<Dependency[]>({type:'archive',request:{type:'inspect',id,inventory:true}}),
  ] as const)).catch(()=>null)
  if(!stale && rows) dependencies.value=Object.fromEntries(rows)
})
async function load(){
  await run(async()=>Promise.all([shop<Entry[]>({type:'archive',request:{type:'list'}}),shop<Inventory>({type:'inventory'})]),([list,items])=>{
    entries.value=list;stock.value=items
  })
}
async function restore(id:string){
  let updated=false
  await run(()=>shop({type:'archive',request:{type:'restore',id}}),()=>{updated=true})
  if(updated)await load()
}
async function resolve(){
  if(!confirm.value || balance.value===null)return
  const secret=password.value
  password.value=''
  let updated=false
  await run(()=>shop({type:'archive',request:{type:'resolve_duplicate',canonical:canonical.value,redundant:redundant.value,balance:balance.value,reason:reason.value,password:secret}}),()=>{
    updated=true;canonical.value='';redundant.value='';balance.value=null;confirm.value=false;reason.value=''
  })
  if(updated)await load()
}
onMounted(load)
</script>
<template>
  <section class="pos-workspace">
    <h1 class="pos-title">{{ t('archiveTitle') }}</h1>
    <p v-if="error" role="alert">{{ t(error) }}</p>
    <ul class="surface pos-form">
      <li v-for="entry in entries" :key="entry.id" class="pos-tools">
        <bdi>{{ entry.name }}</bdi> · {{ entry.date }} · {{ entry.reason }}
        <button class="ui-button px-3" :disabled="busy" @click="restore(entry.id)">{{ t('archiveRestore') }}</button>
      </li>
      <li v-if="!entries.length">{{ t('noRecords') }}</li>
    </ul>
    <form class="surface pos-form" @submit.prevent="resolve">
      <h2>{{ t('resolveStockDuplicates') }}</h2>
      <div class="shop-fields">
        <label>{{ t('canonicalStock') }}<select v-model="canonical" class="pos-input" required>
          <option value="" disabled>{{ t('stockItem') }}</option><option v-for="item in stock?.items" :key="item.id" :value="item.id">{{ displayName(item) }} · {{ t(item.unit) }} · {{ item.physical }}</option></select></label>
        <label>{{ t('redundantStock') }}<select v-model="redundant" class="pos-input" required>
          <option value="" disabled>{{ t('stockItem') }}</option><option v-for="item in stock?.items.filter(row=>row.id!==canonical)" :key="item.id" :value="item.id">{{ displayName(item) }} · {{ t(item.unit) }} · {{ item.physical }}</option></select></label>
        <label>{{ t('stockPhysical') }}<input v-model.number="balance" required type="number" min="0" class="pos-input" /></label>
      </div>
      <ul><li v-for="item in selected" :key="item.id">
        {{ displayName(item) }} · {{ item.physical }} {{ t(item.unit) }} · {{ item.averageCostMicro==null ? t('unknownValue') : money(item.averageCostMicro/1_000_000) }}
        <ul v-if="dependencies[item.id]?.length" class="ms-4">
          <li v-for="(entry,index) in dependencies[item.id]" :key="index">{{ entry.name }} · {{ entry.condition }} {{ entry.quantity }}</li>
        </ul>
      </li></ul>
      <label>{{ t('cancelDeleteReason') }}<input v-model="reason" required class="pos-input" /></label>
      <label>{{ t('adminPassword') }}<input v-model="password" required type="password" autocomplete="current-password" class="pos-input" /></label>
      <label><input v-model="confirm" type="checkbox" required /> {{ t('confirmCanonicalBalance') }}</label>
      <button class="ui-primary px-3 w-fit" :disabled="busy || !confirm">{{ t('resolveStockDuplicates') }}</button>
    </form>
  </section>
</template>
