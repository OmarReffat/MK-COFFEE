<script setup lang="ts">
import { computed, inject, nextTick, onMounted, onUnmounted, ref } from 'vue'
import { useRoute } from 'vue-router'
import { Boxes, Coffee, Package, Plus, ReceiptText } from '@lucide/vue'
import { canAccess } from '../auth/permissions'
import { locale, t } from '../localization'
import type { MessageKey } from '../localization'
import { businessRequest, businessErrors, scaled, amountFor, today, matchesSearch } from '../business/transport'
import type { Action, Reply, Material, Product, ProductDetail, Purchase, Expense, Invoice, SalesReport, ProfitReport, Addon, WasteRecord } from '../business/transport'

const route = useRoute()
const allowed = inject(canAccess, () => false)
const page = computed(() => route.path)
const materialRows = ref<Material[]>([])
const products = ref<Product[]>([])
const details = ref<ProductDetail[]>([])
const purchases = ref<Purchase[]>([])
const addons = ref<Addon[]>([])
const wasteRows = ref<WasteRecord[]>([])
const addonSearch=ref('')
const addonCart=ref<{materialId:string;portions:string}[]>([])
const addonForm=ref({materialId:'',enabled:false,portion:'1',price:'0',auto:false})
const addonEditor=ref<HTMLFormElement>()
const materialFilter=ref<'all'|'ordinary'|'addon'>('all')
const expenses = ref<Expense[]>([])
const report = ref<SalesReport>()
const profit = ref<ProfitReport>()
const lastInvoice = ref<Invoice>()
const busy = ref(false)
const error = ref<MessageKey>()
const saved = ref(false)
const date = ref(today())
const materialForm = ref({name:'',baseUnit:'',discrete:true})
const packForm = ref({parentId:'',name:'',count:'2'})
const stockForm = ref({packId:'',quantity:'1',total:'0',type:'opening' as 'opening'|'issue'|'waste',reason:''})
const purchaseForm = ref({packId:'',quantity:'1',total:'',supplier:''})
const expenseForm = ref({name:'',amount:''})
const productForm = ref({variantId:null as string|null,name:'',unit:'',price:'',cost:'0',extra:'0',auto:false,ingredients:[] as {packId:string;quantity:string}[]})
const editing = ref(false)
const search = ref('')
const cart = ref<{variantId:string;quantity:string}[]>([])
const refundTarget = ref<Invoice>()
const packOptions = computed(()=>materialRows.value.flatMap(m=>m.packs.map(p=>({ ...p, material:m }))))
const selectedStockPack = computed(()=>packOptions.value.find(p=>p.id===stockForm.value.packId))
const selectedPurchasePack = computed(()=>packOptions.value.find(p=>p.id===purchaseForm.value.packId))
const productRows = computed(()=>allowed('products.manage')?details.value:products.value)
const filteredProducts = computed(()=>products.value.filter(p=>matchesSearch(search.value,p.name,p.unit)))
const filteredMaterialRows=computed(()=>materialRows.value.filter(m=>(materialFilter.value==='all'||(materialFilter.value==='addon'?!!m.addon:!m.addon))&&matchesSearch(search.value,m.name,...m.packs.map(p=>p.name))))
const filteredProductRows=computed(()=>productRows.value.filter(p=>matchesSearch(search.value,p.name,p.unit)))
const filteredPurchases=computed(()=>purchases.value.filter(p=>matchesSearch(search.value,p.name,p.supplier,p.packName,p.id)))
const filteredExpenses=computed(()=>expenses.value.filter(e=>matchesSearch(search.value,e.name,e.id)))
const filteredWaste=computed(()=>wasteRows.value.filter(w=>matchesSearch(search.value,w.name,w.reason,w.actorName,w.unit)))
const filteredInvoices=computed(()=>report.value?.invoices.filter(i=>matchesSearch(search.value,i.id,...i.items.flatMap(l=>[l.name,l.unit])))??[])
const filteredAddons=computed(()=>addons.value.filter(a=>matchesSearch(addonSearch.value,a.name,a.baseUnit)))
const unavailableAddons=computed(()=>addonCart.value.filter(l=>!addons.value.some(a=>a.materialId===l.materialId)))
const addonCartRows=computed(()=>addonCart.value.flatMap(l=>{const a=addons.value.find(a=>a.materialId===l.materialId);return a?[{...a,line:l,total:a.priceMinor*scaled(l.portions,0)}]:[]}))
const addonTotal=computed(()=>addonCartRows.value.reduce((sum,l)=>sum+l.total,0))
const canConfigureAddon=computed(()=>allowed('inventory.adjust')&&allowed('products.manage'))
const addonMaterial=computed(()=>materialRows.value.find(m=>m.id===addonForm.value.materialId))
const cartRows=computed(()=>cart.value.flatMap(l=>{const p=products.value.find(p=>p.variantId===l.variantId);return p?[{...p,line:l,total:amountFor(p.priceMinor,scaled(l.quantity))}]:[]}))
const cartTotal=computed(()=>cartRows.value.reduce((s,l)=>s+l.total,0)+addonTotal.value)
const validCart=computed(()=>cartRows.value.length===cart.value.length&&cartRows.value.length>0&&Number.isSafeInteger(cartTotal.value)&&cartTotal.value>0&&cartRows.value.every(l=>scaled(l.line.quantity)>0)&&addonCartRows.value.length===addonCart.value.length&&addonCartRows.value.every(l=>scaled(l.line.portions,0)>0))
const money=(minor:number)=>new Intl.NumberFormat(locale.value==='ar'?'ar-EG':'en-EG',{style:'currency',currency:'EGP',maximumFractionDigits:2}).format(minor/100)
const quantity=(micros:number)=>new Intl.NumberFormat(locale.value==='ar'?'ar-EG':'en-EG',{maximumFractionDigits:6}).format(micros/1e6)
const unitName=(m:Material)=>m.packs.find(p=>!p.parentId)?.name??''
const packLabel=(p:typeof packOptions.value[number])=>p.material.name+' — '+p.name+' ('+quantity(p.baseFactor*1e6)+' '+unitName(p.material)+')'
let live=true
onUnmounted(()=>{live=false})
function apply(r:Reply){
  if(!live)return
  switch(r.kind){
    case 'inventory':materialRows.value=r.data;break
    case 'addons':addons.value=r.data;break
    case 'waste_records':wasteRows.value=r.data;break
    case 'catalog':products.value=r.data;break
    case 'product_details':details.value=r.data;break
    case 'purchases':purchases.value=r.data;break
    case 'expenses':expenses.value=r.data;break
    case 'sales_report':report.value=r.data;break
    case 'profit_report':profit.value=r.data;break
    case 'invoice':lastInvoice.value=r.data;break
  }
}
async function load(){
  if(page.value==='/inventory') {apply(await businessRequest({type:'inventory'}));apply(await businessRequest({type:'waste_records',date:date.value}))}
  if(page.value==='/products'){
    if(allowed('products.manage')) {apply(await businessRequest({type:'product_details'}));if(allowed('inventory.read'))apply(await businessRequest({type:'inventory'}))}
    else apply(await businessRequest({type:'catalog'}))
  }
  if(page.value==='/purchases'){if(allowed('inventory.read'))apply(await businessRequest({type:'inventory'}));apply(await businessRequest({type:'purchases',date:date.value}))}
  if(page.value==='/expenses')apply(await businessRequest({type:'expenses',date:date.value}))
  if(page.value==='/pos'){apply(await businessRequest({type:'catalog'}));apply(await businessRequest({type:'addons'}))}
  if(page.value==='/reports'){apply(await businessRequest({type:'sales_report',date:date.value}));if(allowed('reports.profit.read'))apply(await businessRequest({type:'profit_report',date:date.value}))}
}
async function run(action?:Action, after?:()=>void){
  if(busy.value)return
  busy.value=true;error.value=undefined;saved.value=false
  try{
    if(action){
      apply(await businessRequest(action))
      if(!live)return
      saved.value=true;after?.()
    }
    // Do not report a completed mutation as a failure just because the refresh failed.
    await load()
  }catch(e){if(live)error.value=businessErrors.get(e)??'databaseUnavailable'}
  finally{if(live)busy.value=false}
}
function checked(action:Action, nums:number[], after?:()=>void){
  if(nums.some(n=>!Number.isSafeInteger(n)||n<0)){error.value='invalidBusinessInput';return}
  void run(action,after)
}
function addMaterial(){void run({type:'add_material',...materialForm.value},()=>{materialForm.value={name:'',baseUnit:'',discrete:true}})}
function addPack(){const count=scaled(packForm.value.count,0);checked({type:'add_pack',parentId:packForm.value.parentId,name:packForm.value.name,count},[count],()=>{packForm.value.name='';packForm.value.count='2'})}
function adjust(){const f=stockForm.value,q=scaled(f.quantity),cost=scaled(f.total,2)
  const a:Action=f.type==='opening'?{type:'opening',packId:f.packId,quantityMicros:q,totalMinor:cost}:f.type==='waste'?{type:'waste',packId:f.packId,quantityMicros:q,reason:f.reason,date:date.value}:{type:'issue',packId:f.packId,quantityMicros:q}
  checked(a,f.type==='opening'?[q,cost]:[q],()=>{stockForm.value.quantity='1';stockForm.value.total='0';stockForm.value.reason=''})
}
async function configureAddon(m:Material){
  addonForm.value={materialId:m.id,enabled:!!m.addon,portion:String((m.addon?.portionMicros??1e6)/1e6),price:String((m.addon?.priceMinor??0)/100),auto:m.addon?.autoDeduct??false}
  await nextTick()
  addonEditor.value?.scrollIntoView?.({block:'nearest'})
  addonEditor.value?.querySelector<HTMLInputElement>('input')?.focus({preventScroll:true})
}
function saveAddon(){
  const f=addonForm.value,p=f.enabled?scaled(f.portion):0,price=f.enabled?scaled(f.price,2):0
  checked({type:'configure_addon',materialId:f.materialId,enabled:f.enabled,portionMicros:p,priceMinor:price,autoDeduct:f.enabled&&f.auto},[p,price],()=>{addonForm.value.materialId=''})
}
function addAddon(a:Addon){
  const row=addonCart.value.find(l=>l.materialId===a.materialId)
  if(row)row.portions=String((scaled(row.portions,0)||0)+1)
  else addonCart.value.push({materialId:a.materialId,portions:'1'})
}
function removeProduct(variantId:string){
  cart.value=cart.value.filter(l=>l.variantId!==variantId)
  if(!cart.value.length)addonCart.value=[]
}
function purchase(){const f=purchaseForm.value,q=scaled(f.quantity),cost=scaled(f.total,2);checked({type:'purchase',packId:f.packId,quantityMicros:q,totalMinor:cost,supplier:f.supplier,date:date.value},[q,cost],()=>{purchaseForm.value.total='';purchaseForm.value.quantity='1'})}
function addExpense(){const amount=scaled(expenseForm.value.amount,2);checked({type:'add_expense',name:expenseForm.value.name,amountMinor:amount,date:date.value},[amount],()=>{expenseForm.value={name:'',amount:''}})}
function editProduct(item?:ProductDetail){
  productForm.value=item?{variantId:item.variantId,name:item.name,unit:item.unit,price:String(item.priceMinor/100),cost:String(item.manualCostMinor/100),extra:String(item.extraCostMinor/100),auto:item.autoDeduct,ingredients:item.ingredients.map(i=>({packId:i.packId,quantity:String(i.quantityMicros/1e6)}))}:{variantId:null,name:'',unit:'',price:'',cost:'0',extra:'0',auto:false,ingredients:[]}
  editing.value=true
}
function saveProduct(){
  const f=productForm.value,price=scaled(f.price,2),manual=scaled(f.cost,2),extra=scaled(f.extra,2)
  const ingredients=f.ingredients.map(i=>({packId:i.packId,quantityMicros:scaled(i.quantity)}))
  checked({type:'save_product',variantId:f.variantId,name:f.name,unit:f.unit,priceMinor:price,manualCostMinor:manual,extraCostMinor:extra,autoDeduct:f.auto,ingredients},[price,manual,extra,...ingredients.map(i=>i.quantityMicros)],()=>{editing.value=false})
}
function addCart(p:Product){
  const row=cart.value.find(l=>l.variantId===p.variantId)
  if(row&&Number.isSafeInteger(scaled(row.quantity)))row.quantity=String(scaled(row.quantity)/1e6+1)
  else if(row)row.quantity='1'
  else cart.value.push({variantId:p.variantId,quantity:'1'})
}
function checkout(){
  if(!validCart.value)return
  const lines=cart.value.map(l=>({variantId:l.variantId,quantityMicros:scaled(l.quantity)}))
  const selected=addonCartRows.value.map(l=>({materialId:l.materialId,portions:scaled(l.line.portions,0),expectedPriceMinor:l.priceMinor,expectedPortionMicros:l.portionMicros}))
  checked({type:'checkout',lines,...(selected.length?{addons:selected}:{}),expectedTotalMinor:cartTotal.value,date:today()},[...lines.map(l=>l.quantityMicros),...selected.map(l=>l.portions)],()=>{cart.value=[];addonCart.value=[]})
}
function refund(){
  if(!refundTarget.value)return
  void run({type:'refund',invoiceId:refundTarget.value.id,date:today()},()=>{refundTarget.value=undefined})
}
onMounted(()=>void run())
</script>

<template>
  <div class="grid min-w-0 gap-4">
    <header class="flex flex-wrap items-start justify-between gap-3">
      <div><h1 class="text-3xl font-black">{{ t(route.meta.title!) }}</h1>
        <p v-if="page==='/inventory'" class="mt-1 text-sm text-mk-muted">{{ t('stockIntro') }}</p>
        <p v-else-if="page==='/purchases'" class="mt-1 text-sm text-mk-muted">{{ t('purchaseHelp') }}</p>
        <p v-else-if="page==='/pos'" class="mt-1 text-sm text-mk-muted">{{ t('saleHelp') }}</p>
      </div>
      <button class="ui-button px-3" :disabled="busy" @click="run()">{{ t('reloadData') }}</button>
    </header>
    <div v-if="error" role="alert" class="surface border-mk-red p-3 text-mk-red">{{ t(error) }}</div>
    <div v-if="saved" role="status" class="surface p-3 text-mk-green">{{ t('saved') }}</div>
    <div v-if="busy" role="status" class="text-sm text-mk-muted">{{ t('working') }}</div>

    <label v-if="page!=='/pos'" class="surface biz-field p-3">{{ t('searchRecords') }}<input v-model="search" type="search"></label>
    <template v-if="page==='/inventory'">
      <div class="grid gap-3 sm:grid-cols-2">
        <div class="surface p-4"><span class="text-mk-muted">{{ t('materials') }}</span><strong class="block text-2xl font-black">{{ materialRows.length }}</strong></div>
        <div class="surface p-4"><span class="text-mk-muted">{{ t('stockValue') }}</span><strong class="block text-2xl font-black">{{ money(materialRows.reduce((sum,m)=>sum+m.valueMinor,0)) }}</strong></div>
      </div>
      <div v-if="allowed('inventory.adjust')" class="grid gap-3 lg:grid-cols-2">
        <form class="surface grid content-start gap-3 p-4" @submit.prevent="addMaterial">
          <h2 class="text-lg font-extrabold">{{ t('addMaterial') }}</h2>
          <label class="biz-field">{{ t('material') }}<input v-model.trim="materialForm.name" required maxlength="80"></label>
          <label class="biz-field">{{ t('baseUnit') }}<input v-model.trim="materialForm.baseUnit" required maxlength="80"></label>
          <label class="flex items-center gap-2"><input v-model="materialForm.discrete" type="checkbox">{{ t('discreteUnit') }}</label>
          <button class="ui-primary px-3" :disabled="busy">{{ t('save') }}</button>
        </form>
        <form class="surface grid content-start gap-3 p-4" @submit.prevent="addPack">
          <h2 class="text-lg font-extrabold">{{ t('addPack') }}</h2>
          <label class="biz-field">{{ t('parentPack') }}<select v-model="packForm.parentId" required><option value="">{{ t('choosePack') }}</option><option v-for="p in packOptions" :key="p.id" :value="p.id">{{ packLabel(p) }}</option></select></label>
          <label class="biz-field">{{ t('packName') }}<input v-model.trim="packForm.name" required maxlength="80"></label>
          <label class="biz-field">{{ t('packCount') }}<input v-model="packForm.count" type="text" inputmode="numeric" required></label>
          <button class="ui-primary px-3" :disabled="busy||!packOptions.length">{{ t('save') }}</button>
        </form>
        <form class="surface grid gap-3 p-4 lg:col-span-2" @submit.prevent="adjust">
          <h2 class="text-lg font-extrabold">{{ t('stockActions') }}</h2>
          <div class="grid gap-3 sm:grid-cols-2">
            <label class="biz-field">{{ t('stockActions') }}<select v-model="stockForm.type"><option value="opening">{{ t('openingStock') }}</option><option value="issue">{{ t('manualIssue') }}</option><option value="waste">{{ t('waste') }}</option></select></label>
            <label class="biz-field">{{ t('choosePack') }}<select v-model="stockForm.packId" required><option value="">{{ t('choosePack') }}</option><option v-for="p in packOptions" :key="p.id" :value="p.id">{{ packLabel(p) }}</option></select></label>
            <label class="biz-field">{{ t('quantity') }}<input v-model="stockForm.quantity" type="text" inputmode="decimal" required></label>
            <template v-if="stockForm.type==='waste'"><label class="biz-field">{{ t('wasteReason') }}<input v-model.trim="stockForm.reason" required maxlength="80"></label><label class="biz-field">{{ t('businessDate') }}<input v-model="date" type="date" required :disabled="busy" @change="run()"></label></template>
            <label v-if="stockForm.type==='opening'" class="biz-field">{{ t('totalCost') }}<input v-model="stockForm.total" type="text" inputmode="decimal" required></label>
          </div>
          <p v-if="selectedStockPack" class="text-sm text-mk-muted">{{ t('baseQuantity') }}: {{ quantity(scaled(stockForm.quantity)*selectedStockPack.baseFactor || 0) }} {{ unitName(selectedStockPack.material) }}</p>
          <p class="text-sm text-mk-muted">{{ t(stockForm.type==='opening'?'openingHelp':stockForm.type==='waste'?'wasteHelp':'issueHelp') }}</p>
          <button class="ui-primary px-3" :disabled="busy||!packOptions.length">{{ t('save') }}</button>
        </form>
      </div>
      <label class="surface biz-field p-3">{{ t('filterMaterials') }}<select v-model="materialFilter"><option value="all">{{ t('allMaterials') }}</option><option value="ordinary">{{ t('ordinaryMaterials') }}</option><option value="addon">{{ t('addonMaterials') }}</option></select></label>
      <form v-if="addonMaterial && canConfigureAddon" ref="addonEditor" class="surface grid gap-3 p-4" @submit.prevent="saveAddon">
        <h2 class="font-extrabold">{{ t('addonSettings') }} · {{ addonMaterial.name }}</h2>
        <label class="flex items-center gap-2"><input v-model="addonForm.enabled" type="checkbox">{{ t('addonEnabled') }}</label>
        <template v-if="addonForm.enabled">
          <div class="grid gap-3 sm:grid-cols-2"><label class="biz-field">{{ t('addonPortion') }} ({{ unitName(addonMaterial) }})<input v-model="addonForm.portion" type="text" inputmode="decimal" required></label><label class="biz-field">{{ t('addonPrice') }}<input v-model="addonForm.price" type="text" inputmode="decimal" required></label></div>
          <label class="flex items-center gap-2"><input v-model="addonForm.auto" type="checkbox">{{ t('addonAuto') }}</label>
          <p class="text-sm text-mk-muted">{{ t('addonHelp') }}</p>
        </template>
        <div class="flex gap-2"><button class="ui-primary flex-1 px-3" :disabled="busy">{{ t('save') }}</button><button type="button" class="ui-button px-3" @click="addonForm.materialId=''">{{ t('cancel') }}</button></div>
      </form>
      <section class="grid gap-3 sm:grid-cols-2">
        <article v-for="m in filteredMaterialRows" :key="m.id" class="surface grid gap-3 p-4">
          <div class="flex items-center justify-between gap-2"><h2 class="flex items-center gap-2 text-lg font-extrabold"><Boxes :size="20" aria-hidden="true"/>{{ m.name }}</h2><strong class="text-mk-brown">{{ quantity(m.stockMicros) }} {{ unitName(m) }}</strong></div>
          <div v-if="m.addon" class="flex flex-wrap gap-2 text-sm"><b>{{ t('addon') }}</b><span>{{ quantity(m.addon.portionMicros) }} {{ unitName(m) }} · {{ money(m.addon.priceMinor) }} · {{ t(m.addon.autoDeduct?'automaticDeductionShort':'manualDeduction') }}</span></div>
          <div class="grid gap-1 text-sm text-mk-muted"><span v-for="p in m.packs.filter(p=>p.parentId)" :key="p.id">1 {{ p.name }} = {{ p.parentCount }} {{ m.packs.find(parent=>parent.id===p.parentId)?.name }} = {{ p.baseFactor }} {{ unitName(m) }}</span></div>
          <div class="flex flex-wrap justify-between gap-2 border-t border-mk-line pt-3 text-sm"><span>{{ t('stockValue') }}: <b>{{ money(m.valueMinor) }}</b></span><span>{{ t('averageCost') }}: <b>{{ m.stockMicros>0 ? (m.valueMinor*1e6/m.stockMicros/100).toLocaleString(locale,{maximumFractionDigits:6}) : '0' }}</b></span></div>
          <button v-if="canConfigureAddon" class="ui-button justify-self-start px-3" :disabled="busy" @click="configureAddon(m)">{{ t('addonEdit') }}</button>
        </article>
      </section>
      <p v-if="!busy&&!filteredMaterialRows.length" class="surface p-4 text-mk-muted">{{ t(search||materialFilter!=='all'?'noSearchResults':'noRecords') }}</p>
      <section class="surface grid gap-3 p-4">
        <h2 class="font-extrabold">{{ t('wasteRecords') }} · {{ t('wasteCost') }}: {{ money(wasteRows.reduce((sum,w)=>sum+w.costMinor,0)) }}</h2>
        <label class="biz-field">{{ t('businessDate') }}<input v-model="date" type="date" required :disabled="busy" @change="run()"></label>
        <p v-if="!busy&&!filteredWaste.length" class="text-mk-muted">{{ t(search?'noSearchResults':'noRecords') }}</p>
        <article v-for="w in filteredWaste" :key="w.id" class="grid gap-1 border-t border-mk-line py-3"><div class="flex flex-wrap justify-between gap-2"><b>{{ w.name }} · {{ quantity(w.quantityMicros) }} {{ w.unit }}</b><strong>{{ money(w.costMinor) }}</strong></div><p>{{ w.reason }}</p><span class="text-sm text-mk-muted">{{ t('recordedBy') }}: {{ w.actorName }} · {{ new Date(w.time).toLocaleString(locale) }}</span></article>
      </section>
    </template>

    <template v-if="page==='/purchases'||page==='/expenses'||page==='/reports'">
      <label class="surface biz-field p-3">{{ t('businessDate') }}<input v-model="date" type="date" required :disabled="busy" @change="run()"></label>
    </template>
    <template v-if="page==='/purchases'">
      <form v-if="allowed('purchases.manage')" class="surface grid gap-3 p-4" @submit.prevent="purchase">
        <h2 class="text-lg font-extrabold">{{ t('recordPurchase') }}</h2>
        <label class="biz-field">{{ t('choosePack') }}<select v-model="purchaseForm.packId" required><option value="">{{ t('choosePack') }}</option><option v-for="p in packOptions" :key="p.id" :value="p.id">{{ packLabel(p) }}</option></select></label>
        <div class="grid gap-3 sm:grid-cols-2">
          <label class="biz-field">{{ t('quantity') }}<input v-model="purchaseForm.quantity" type="text" inputmode="decimal" required></label>
          <label class="biz-field">{{ t('totalCost') }}<input v-model="purchaseForm.total" type="text" inputmode="decimal" required></label>
        </div>
        <label class="biz-field">{{ t('supplier') }}<input v-model.trim="purchaseForm.supplier" maxlength="80" required></label>
        <div v-if="selectedPurchasePack" class="rounded-lg bg-mk-bg p-3 text-sm">{{ t('baseQuantity') }}: <b>{{ quantity(scaled(purchaseForm.quantity)*selectedPurchasePack.baseFactor||0) }} {{ unitName(selectedPurchasePack.material) }}</b></div>
        <button class="ui-primary px-3" :disabled="busy||!packOptions.length">{{ t('save') }}</button>
      </form>
      <section class="surface grid gap-2 p-4">
        <h2 class="text-lg font-extrabold">{{ t('purchases') }} · {{ money(purchases.reduce((s,p)=>s+p.totalMinor,0)) }}</h2>
        <p v-if="!busy&&!filteredPurchases.length" class="text-mk-muted">{{ t(search?'noSearchResults':'noRecords') }}</p>
        <div v-for="p in filteredPurchases" :key="p.id" class="flex flex-wrap justify-between gap-2 border-t border-mk-line py-3"><div><b>{{ p.name }}</b><p class="text-sm text-mk-muted">{{ quantity(p.packQuantityMicros) }} {{ p.packName }} · {{ p.supplier }}</p></div><strong>{{ money(p.totalMinor) }}</strong></div>
      </section>
    </template>
    <template v-if="page==='/expenses'">
      <form v-if="allowed('expenses.manage')" class="surface grid gap-3 p-4" @submit.prevent="addExpense">
        <h2 class="text-lg font-extrabold">{{ t('operatingExpense') }}</h2>
        <label class="biz-field">{{ t('expenseName') }}<input v-model.trim="expenseForm.name" maxlength="80" required></label>
        <label class="biz-field">{{ t('amount') }}<input v-model="expenseForm.amount" type="text" inputmode="decimal" required></label>
        <button class="ui-primary px-3" :disabled="busy">{{ t('save') }}</button>
      </form>
      <section class="surface grid gap-2 p-4"><h2 class="text-lg font-extrabold">{{ t('expenses') }} · {{ money(expenses.reduce((s,e)=>s+e.amountMinor,0)) }}</h2><p v-if="!busy&&!filteredExpenses.length" class="text-mk-muted">{{ t(search?'noSearchResults':'noRecords') }}</p><div v-for="e in filteredExpenses" :key="e.id" class="flex justify-between gap-2 border-t border-mk-line py-3"><b>{{ e.name }}</b><strong>{{ money(e.amountMinor) }}</strong></div></section>
    </template>

    <template v-if="page==='/products'">
      <button v-if="allowed('products.manage')&&!editing" class="ui-primary justify-self-start px-4" :disabled="busy" @click="editProduct()"><Plus :size="18" aria-hidden="true"/>{{ t('addProduct') }}</button>
      <form v-if="editing&&allowed('products.manage')" class="surface grid gap-3 p-4" @submit.prevent="saveProduct">
        <h2 class="text-lg font-extrabold">{{ t(productForm.variantId?'edit':'addProduct') }}</h2>
        <div class="grid gap-3 sm:grid-cols-2">
          <label class="biz-field">{{ t('productName') }}<input v-model.trim="productForm.name" maxlength="80" required></label>
          <label class="biz-field">{{ t('sellingUnit') }}<input v-model.trim="productForm.unit" maxlength="80" required></label>
          <label class="biz-field">{{ t('sellingPrice') }}<input v-model="productForm.price" type="text" inputmode="decimal" required></label>
          <label v-if="productForm.auto" class="biz-field">{{ t('additionalCost') }}<input v-model="productForm.extra" type="text" inputmode="decimal" required></label><label v-else class="biz-field">{{ t('manualCost') }}<input v-model="productForm.cost" type="text" inputmode="decimal" required></label>
        </div>
        <label class="flex min-h-11 items-center gap-2 rounded-lg border border-mk-line p-3 font-bold"><input v-model="productForm.auto" type="checkbox">{{ t('automaticDeduction') }}</label>
        <p class="text-sm text-mk-muted">{{ t('autoHelp') }}</p>
        <div v-for="(l,i) in productForm.ingredients" :key="i" class="grid gap-2 rounded-lg border border-mk-line p-3 sm:grid-cols-[1fr_1fr_auto]">
          <label class="biz-field">{{ t('choosePack') }}<select v-model="l.packId" required><option value="">{{ t('choosePack') }}</option><option v-for="p in packOptions" :key="p.id" :value="p.id">{{ packLabel(p) }}</option></select></label>
          <label class="biz-field">{{ t('ingredientQty') }}<input v-model="l.quantity" type="number" required min="0.000001" step="0.000001"></label>
          <button type="button" class="ui-button self-end px-3" @click="productForm.ingredients.splice(i,1)">{{ t('removeLine') }}</button>
        </div>
        <button type="button" class="ui-button px-3" :disabled="!packOptions.length" @click="productForm.ingredients.push({packId:'',quantity:'1'})">{{ t('addIngredient') }}</button>
        <div class="flex flex-wrap gap-2"><button class="ui-primary flex-1 px-4" :disabled="busy||productForm.auto&&!productForm.ingredients.length">{{ t('save') }}</button><button type="button" class="ui-button px-4" @click="editing=false">{{ t('cancel') }}</button></div>
      </form>
      <section class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
        <article v-for="item in filteredProductRows" :key="item.variantId" class="surface grid gap-2 p-4">
          <span class="module-icon"><Package :size="23" aria-hidden="true"/></span><h2 class="font-extrabold">{{ item.name }}</h2>
          <span>{{ money(item.priceMinor) }} / {{ item.unit }}</span>
          <span class="text-sm text-mk-muted">{{ t(item.autoDeduct?'automaticDeductionShort':'manualDeduction') }}</span>
          <button v-if="allowed('products.manage')" class="ui-button px-3" :disabled="busy" @click="editProduct(details.find(d=>d.variantId===item.variantId))">{{ t('edit') }}</button>
        </article>
      </section>
      <p v-if="!busy&&!filteredProductRows.length" class="surface p-4 text-mk-muted">{{ t(search?'noSearchResults':'noRecords') }}</p>
    </template>

    <template v-if="page==='/pos'">
      <div class="grid gap-4 xl:grid-cols-[minmax(0,1fr)_minmax(300px,0.65fr)]">
        <section class="surface grid content-start gap-3 p-4">
          <label class="biz-field">{{ t('searchProducts') }}<input v-model="search" type="search"></label>
          <div class="grid gap-3 sm:grid-cols-2">
            <button v-for="p in filteredProducts" :key="p.variantId" class="biz-product text-start" :disabled="busy" @click="addCart(p)"><span class="module-icon"><Coffee :size="22" aria-hidden="true"/></span><b>{{ p.name }}</b><span>{{ money(p.priceMinor) }} / {{ p.unit }}</span><span class="text-xs text-mk-muted">{{ t(p.autoDeduct?'automaticDeductionShort':'manualDeduction') }}</span></button>
          </div>
          <p v-if="!busy&&!filteredProducts.length" class="text-mk-muted">{{ t(search?'noSearchResults':'noRecords') }}</p>
          <div v-if="addons.length" class="grid gap-3 border-t border-mk-line pt-3">
            <h2 class="font-extrabold">{{ t('addons') }}</h2>
            <label class="biz-field">{{ t('searchAddons') }}<input v-model="addonSearch" type="search"></label>
            <div class="grid gap-2 sm:grid-cols-2"><button v-for="a in filteredAddons" :key="a.materialId" class="biz-product text-start" :disabled="busy||!cart.length" @click="addAddon(a)"><b>{{ a.name }}</b><span>{{ money(a.priceMinor) }} · {{ quantity(a.portionMicros) }} {{ a.baseUnit }}</span><span class="text-xs text-mk-muted">{{ t(a.autoDeduct?'automaticDeductionShort':'manualDeduction') }}</span></button></div>
            <p v-if="!filteredAddons.length" class="text-sm text-mk-muted">{{ t('noSearchResults') }}</p>
          </div>
        </section>
        <section class="surface grid content-start gap-3 p-4">
          <h2 class="font-extrabold">{{ t('currentOrder') }}</h2>
          <div v-for="p in cartRows" :key="p.variantId" class="grid gap-2 border-t border-mk-line pt-3">
            <b>{{ p.name }}</b><label class="biz-field">{{ t('quantity') }} · {{ p.unit }}<input v-model="p.line.quantity" type="text" inputmode="decimal"></label>
            <div class="flex items-center justify-between gap-2"><strong>{{ Number.isFinite(p.total)?money(p.total):'—' }}</strong><button class="ui-button px-3" @click="removeProduct(p.variantId)">{{ t('removeLine') }}</button></div>
          </div>
          <div v-for="a in unavailableAddons" :key="a.materialId" class="flex justify-between gap-2 border-t border-mk-line pt-3"><span class="text-mk-red">{{ t('businessRecordMissing') }}</span><button class="ui-button px-3" @click="addonCart=addonCart.filter(l=>l.materialId!==a.materialId)">{{ t('removeLine') }}</button></div>
          <div v-for="a in addonCartRows" :key="a.materialId" class="grid gap-2 border-t border-mk-line pt-3">
            <b>{{ t('addon') }} · {{ a.name }}</b><label class="biz-field">{{ t('addonPortions') }}<input v-model="a.line.portions" type="text" inputmode="numeric"></label>
            <div class="flex justify-between gap-2"><strong>{{ Number.isFinite(a.total)?money(a.total):'—' }}</strong><button class="ui-button px-3" @click="addonCart=addonCart.filter(l=>l.materialId!==a.materialId)">{{ t('removeLine') }}</button></div>
          </div>
          <p v-if="!cart.length" class="text-mk-muted">{{ t('noRecords') }}</p>
          <div class="flex justify-between gap-2 border-t border-mk-line pt-3 font-extrabold"><span>{{ t('saleTotal') }}</span><span>{{ validCart?money(cartTotal):'—' }}</span></div>
          <button class="ui-primary px-4" :disabled="busy||!validCart" @click="checkout">{{ t('checkoutCash') }}</button>
        </section>
      </div>
      <section v-if="lastInvoice" class="surface grid gap-2 p-4">
        <h2 class="flex gap-2 font-extrabold"><ReceiptText :size="20" aria-hidden="true"/>{{ t('invoiceSaved') }}</h2><span class="break-all text-xs text-mk-muted">{{ t('invoiceNumber') }}: {{ lastInvoice.id }}</span>
        <div v-for="(l,i) in lastInvoice.items" :key="i" class="flex justify-between gap-2 border-t border-mk-line pt-2"><span>{{ quantity(l.quantityMicros) }} {{ l.isAddon?t('addon'):l.unit }} · {{ l.name }}</span><b>{{ money(l.totalMinor) }}</b></div>
        <strong>{{ money(lastInvoice.totalMinor) }}</strong>
      </section>
    </template>

    <template v-if="page==='/reports'">
      <section v-if="report" class="surface p-4"><span class="text-mk-muted">{{ t('salesTotal') }}</span><strong class="block text-2xl font-black">{{ money(report.salesMinor) }}</strong></section>
      <section v-if="profit" class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
        <div v-for="[label,value] in ([['costOfSales',profit.cogsMinor],['grossProfit',profit.grossMinor],['expenses',profit.expensesMinor],['wasteCost',profit.wasteMinor],['netProfit',profit.netMinor],['addonSales',profit.addonSalesMinor],['addonCost',profit.addonCostMinor],['stockPurchases',profit.purchasesMinor],['cashFlow',profit.cashFlowMinor]] as [MessageKey,number][])" :key="label" class="surface p-4"><span class="text-sm text-mk-muted">{{ t(label) }}</span><strong class="block text-xl font-black">{{ money(value) }}</strong></div>
      </section>
      <p v-if="profit&&(profit.estimatedLines||profit.unknownCostLines)" class="surface p-3 text-sm">{{ t('estimatedProfit') }}</p>
      <p v-else-if="!allowed('reports.profit.read')" class="text-sm text-mk-muted">{{ t('profitRestricted') }}</p>
      <section v-if="report" class="surface grid gap-3 p-4"><h2 class="font-extrabold">{{ t('reports') }}</h2><p v-if="!filteredInvoices.length" class="text-mk-muted">{{ t(search?'noSearchResults':'noRecords') }}</p>
        <article v-for="inv in filteredInvoices" :key="inv.id" class="grid gap-2 rounded-lg border border-mk-line p-3">
          <div class="flex flex-wrap justify-between gap-2"><b>{{ money(inv.totalMinor) }}</b><span class="text-xs text-mk-muted">{{ new Date(inv.time).toLocaleString(locale) }}</span></div>
          <span class="break-all text-xs text-mk-muted">{{ inv.id }}</span>
          <p v-for="(l,i) in inv.items" :key="i" class="flex justify-between gap-2 text-sm"><span>{{ quantity(l.quantityMicros) }} {{ l.isAddon?t('addon'):l.unit }} · {{ l.name }}</span><span>{{ money(l.totalMinor) }}</span></p>
          <span v-if="inv.reversed||inv.reversalOf" class="text-sm text-mk-muted">{{ t(inv.reversalOf?'refundRecord':'reversed') }}</span>
          <button v-else-if="allowed('pos.refund')" class="ui-button justify-self-start px-3" :disabled="busy" @click="refundTarget=inv">{{ t('refundInvoice') }}</button>
          <div v-if="refundTarget?.id===inv.id" class="grid gap-2 rounded-lg border border-mk-red p-3" role="group"><p>{{ t('refundNotice') }}</p><button class="ui-primary px-3" :disabled="busy" @click="refund">{{ t('refundInvoice') }}</button><button class="ui-button px-3" @click="refundTarget=undefined">{{ t('cancel') }}</button></div>
        </article>
      </section>
    </template>
  </div>
</template>
<style scoped>
.biz-field{display:grid;gap:.3rem;font-weight:700;min-width:0}
.biz-field input,.biz-field select{width:100%;min-width:0;min-height:44px;border:1px solid var(--control-line);border-radius:10px;background:var(--surface);color:var(--ink);padding:.55rem .7rem;font:inherit}
.biz-field input:focus,.biz-field select:focus{outline:2px solid var(--focus);outline-offset:2px}
.biz-product{display:grid;gap:.55rem;border:1px solid var(--line);border-radius:12px;background:var(--surface-soft);padding:1rem;min-width:0}
.biz-product:hover{border-color:var(--focus)}
</style>
