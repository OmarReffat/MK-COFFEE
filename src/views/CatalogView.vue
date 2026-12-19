<script setup lang="ts">
import ArchiveButton from '../shop/ArchiveButton.vue'
import IngredientEditor from '../shop/IngredientEditor.vue'
import { Coffee, Folder, Package, Plus } from '@lucide/vue'
import { computed, inject, onMounted, ref } from 'vue'
import { useRoute } from 'vue-router'
import type { ProductType } from '../inventory/transport'
import { canAccess } from '../auth/permissions'
import { t } from '../localization'
import { catalogAction, minorInput, money, parseMinor, productName } from '../pos/transport'
import type { Catalog, CatalogAction, Category, ImageEdit, Product } from '../pos/transport'
import { displayName, shop } from '../shop/transport'
import type { Inventory } from '../shop/transport'
import { useRequest } from '../pos/useRequest'

const allowed = inject(canAccess, () => false)
const { busy, error, run } = useRequest()
const data = ref<Catalog>()
const route = useRoute()
const beans = computed(() => route.path === '/beans')
const productType = ref<ProductType>('regular')
const priorType = ref<ProductType>()
const stockSource = ref<'new' | 'existing' | 'replace'>('new')
const itemId = ref('')
const itemSearch = ref('')
const inventory = ref<Inventory>()
const eligibleItems = computed(() => inventory.value?.items.filter(item => item.active &&
  (productType.value === 'weight' ? item.unit === 'g' : ['each', 'bottle', 'can', 'sachet', 'tea_bag'].includes(item.unit)) &&
  (item.id === itemId.value || [item.name, item.translated].some(name => name?.toLowerCase().includes(itemSearch.value.trim().toLowerCase())))) ?? [])
const selectedItem = computed(() => eligibleItems.value.find(item => item.id === itemId.value))
const opening = ref(0)
const minimum = ref(0)
const measureLabel = ref('')
const search = ref('')
const categoryFilter = ref('')
const filtered = computed(() => data.value?.products.filter(product =>
  (!beans.value || product.productType === 'weight') &&
  (!route.query.record || route.query.record === product.id) &&
  (!categoryFilter.value || product.categoryId === categoryFilter.value) &&
  [product.name, product.translatedName].some(name => name?.toLowerCase().includes(search.value.trim().toLowerCase())),
) ?? [])
const editor = ref<HTMLDialogElement>()
const confirmation = ref<HTMLDialogElement>()
const entryType = ref<'product' | 'category'>('product')
const id = ref<string | null>(null)
const name = ref('')
const translated = ref('')
const category = ref('')
const price = ref('')
const cost = ref('')
const active = ref(true)
const image = ref<ImageEdit>({ type: 'keep' })
const preview = ref<string | null>(null)
const imageBusy = ref(false)
let imageSelection = 0

function load() {
  void run(() => catalogAction({ type: allowed('products.manage') ? 'manage' : 'read' }), result => { data.value = result })
}

function open(type: 'product' | 'category', entry?: Product | Category) {
  if (busy.value) return
  imageSelection++
  imageBusy.value = false
  entryType.value = type
  const product = entry && 'priceMinor' in entry ? entry : undefined
  id.value = entry?.id ?? null
  priorType.value = product?.productType
  productType.value = product?.productType ?? (beans.value ? 'weight' : 'regular')
  stockSource.value = product?.stock?.linked ? 'existing' : 'new'
  itemId.value = product?.stock?.itemId ?? ''
  itemSearch.value = ''
  opening.value = 0
  minimum.value = product?.stock?.minimum ?? 0
  measureLabel.value = product?.stock?.measureLabel ?? ''
  name.value = entry?.name ?? ''
  translated.value = product?.translatedName ?? ''
  category.value = product?.categoryId ?? data.value?.categories[0]?.id ?? ''
  price.value = product ? minorInput(product.priceMinor) : ''
  cost.value = product?.costMinor === undefined ? '' : minorInput(product.costMinor)
  active.value = entry?.active ?? true
  image.value = { type: 'keep' }
  preview.value = product?.image ?? null
  error.value = undefined
  editor.value?.showModal()
  if (type === 'product' && allowed('inventory.read')) {
    void shop<Inventory>({type: 'inventory'}).then(result => { inventory.value = result }).catch(() => { inventory.value = undefined })
  }
}

function removeImage() {
  imageSelection++
  imageBusy.value = false
  preview.value = null
  image.value = { type: 'remove' }
}

function selectImage(event: Event) {
  const input = event.currentTarget as HTMLInputElement
  const file = input.files?.[0]
  input.value = ''
  if (!file) return
  if (file.size > 512 * 1024 || !['image/png', 'image/jpeg'].includes(file.type)) {
    error.value = 'invalidImage'
    return
  }
  const selection = ++imageSelection
  imageBusy.value = true
  error.value = undefined
  const reader = new FileReader()
  reader.onloadend = () => {
    if (selection !== imageSelection) return
    imageBusy.value = false
    if (typeof reader.result !== 'string') { error.value = 'invalidImage'; return }
    image.value = { type: 'replace', data: reader.result }
    preview.value = reader.result
  }
  reader.readAsDataURL(file)
}

function save() {
  if (imageBusy.value) return
  let action: CatalogAction
  if (entryType.value === 'category') {
    action = { type: 'save_category', id: id.value, name: name.value, active: active.value }
  } else {
    const priceMinor = parseMinor(price.value)
    const costMinor = cost.value.trim() ? parseMinor(cost.value) : null
    if (priceMinor === null || (cost.value.trim() && costMinor === null)) { error.value = 'invalidCatalog'; return }
    action = {
      type: 'save_product', id: id.value, name: name.value, translatedName: translated.value || null,
      categoryId: category.value, priceMinor, costMinor, active: active.value, image: image.value,
      stock: { productType: productType.value, opening: productType.value === priorType.value && stockSource.value !== 'replace' ? 0 : opening.value, minimum: minimum.value, measureLabel: measureLabel.value },
    }
    if (productType.value !== 'regular' && stockSource.value === 'existing') {
      if (!selectedItem.value) { error.value = 'invalidStock'; return }
      action = { type: 'save_linked_product', product: action, itemId: itemId.value, weighed: productType.value === 'weight' }
    } else if (productType.value !== 'regular' && stockSource.value === 'replace') {
      action = { type: 'save_new_stock_product', product: action }
    }
  }
  void run(() => catalogAction(action), result => { data.value = result; editor.value?.close() })
}

function deleteEntry() {
  if (!id.value) return
  const action: CatalogAction = { type: entryType.value === 'product' ? 'delete_product' : 'delete_category', id: id.value }
  void run(() => catalogAction(action), result => {
    data.value = result
    confirmation.value?.close()
    editor.value?.close()
  })
}

onMounted(load)
</script>

<template>
  <section class="pos-workspace" :aria-busy="busy">
    <RouterLink v-if="allowed('cash.manage')" to="/catalog-archive" class="ui-button px-3 w-fit">{{ t('archiveTitle') }}</RouterLink>
    <header class="pos-heading">
      <h1 class="pos-title"><Package :size="23" aria-hidden="true" />{{ t(beans ? 'beans' : 'products') }}</h1>
      <div v-if="allowed('products.manage') && data" class="pos-tools">
        <button type="button" class="ui-button gap-2 px-3" :disabled="busy" @click="open('category')"><Folder :size="17" aria-hidden="true" />{{ t('addCategory') }}</button>
        <button type="button" class="ui-primary gap-2 px-3" :disabled="busy || !data.categories.length" @click="open('product')"><Plus :size="18" aria-hidden="true" />{{ t('addProduct') }}</button>
      </div>
    </header>
    <p v-if="error" role="alert" class="surface p-3 text-mk-red">{{ t(error) }}</p>
    <button v-if="error && !data" class="ui-button w-fit px-3" type="button" @click="load">{{ t('retry') }}</button>
    <p v-if="!data && busy" role="status">{{ t('working') }}</p>

    <section v-if="data && allowed('products.manage')" class="surface pos-form">
      <h2 class="font-black">{{ t('catalogCategories') }}</h2>
      <p v-if="!data.categories.length" class="text-mk-muted">{{ t('noCategories') }}</p>
      <div v-else class="pos-tools">
        <button v-for="entry in data.categories" :key="entry.id" type="button" class="ui-button gap-2 px-3" :disabled="busy" @click="open('category', entry)">
          <Folder :size="16" aria-hidden="true" />{{ entry.name }}<small v-if="!entry.active">· {{ t('disabled') }}</small>
        </button>
      </div>
    </section>
    <div v-if="data" class="catalog-prices">
      <label class="grid gap-1">{{ t('searchProducts') }}<input v-model="search" class="pos-input" type="search" /></label>
      <label class="grid gap-1">{{ t('category') }}<select v-model="categoryFilter" class="pos-input">
        <option value="">{{ t('allCategories') }}</option><option v-for="entry in data.categories" :key="entry.id" :value="entry.id">{{ entry.name }}</option>
      </select></label>
    </div>
    <RouterLink v-if="route.query.record" :to="route.path" class="ui-button w-fit px-3">{{ t('clearRecordFilter') }}</RouterLink>
    <div v-if="filtered.length" class="pos-products catalog-products">
      <article v-for="product in filtered" :key="product.id" class="surface catalog-card">
        <div class="pos-product-media">
          <img v-if="product.image" :src="product.image" alt="" loading="lazy" />
          <Coffee v-else :size="40" :stroke-width="1.25" aria-hidden="true" />
        </div>
        <div class="grid gap-2 p-3">
          <h2 class="break-words font-black"><bdi>{{ productName(product) }}</bdi></h2>
          <p class="text-xs text-mk-muted">{{ data?.categories.find(entry => entry.id === product.categoryId)?.name }} · {{ t(product.active ? 'active' : 'disabled') }}</p>
          <strong><bdi>{{ money(product.priceMinor) }}</bdi> <small v-if="product.productType === 'weight'">{{ t('perKg') }}</small></strong>
          <small v-if="product.stock" :class="product.stock.available <= product.stock.minimum ? 'text-mk-red' : 'text-mk-green'">
            {{ t(product.stock.available === 0 ? 'stockEmpty' : product.stock.available <= product.stock.minimum ? 'stockLow' : 'stockAvailable') }} ·
            {{ product.stock.available }} {{ product.productType === 'weight' ? t('gram') : product.stock.measureLabel || t('each') }}
          </small>
          <RouterLink v-if="product.stock && product.stock.available > 0 && allowed('inventory.read') && allowed('inventory.adjust')"
            :to="{ path: '/inventory', query: { product: product.stock.itemId || product.id, adjust: 'damage' } }"
            class="ui-button px-3">{{ t('recordDamage') }}</RouterLink>
          <RouterLink v-if="product.stock && allowed('inventory.read')" :to="{ path: '/inventory', query: { product: product.id } }" class="ui-button px-3">{{ t('stockMovements') }}</RouterLink>
          <small v-if="product.costMinor !== undefined" class="text-mk-muted">{{ t('cost') }} · <bdi>{{ money(product.costMinor) }}</bdi></small>
          <button v-if="allowed('products.manage')" type="button" class="ui-button w-fit px-3" :disabled="busy" @click="open('product', product)">{{ t('edit') }}</button>
          <ArchiveButton v-if="allowed('cash.manage')" :id="product.id" :name="productName(product)" @deleted="load" />
          <IngredientEditor v-if="allowed('products.manage') && product.productType !== 'weight'" :product-id="product.id" />
        </div>
      </article>
    </div>
    <p v-else-if="data" class="surface p-5 text-mk-muted">{{ t('noProducts') }}</p>

    <dialog ref="editor" class="surface table-dialog" aria-labelledby="catalog-editor-title">
      <form class="pos-form" @submit.prevent="save">
        <h2 id="catalog-editor-title" class="text-xl font-black">{{ t(entryType === 'product' ? (id ? 'editProduct' : 'addProduct') : (id ? 'editCategory' : 'addCategory')) }}</h2>
        <label class="grid gap-1 font-bold">{{ t(entryType === 'product' ? 'productName' : 'category') }}
          <input v-model="name" class="pos-input" autofocus required :disabled="busy" />
        </label>
        <template v-if="entryType === 'product'">
          <label class="grid gap-1">{{ t('translatedName') }}<input v-model="translated" dir="ltr" class="pos-input" :disabled="busy" /></label>
          <label class="grid gap-1">{{ t('category') }}
            <select v-model="category" class="pos-input" required :disabled="busy">
              <option v-for="entry in data?.categories" :key="entry.id" :value="entry.id">{{ entry.name }}</option>
            </select>
          </label>
          <label class="grid gap-1">{{ t('productType') }}
            <select v-model="productType" class="pos-input" :disabled="busy">
              <option value="regular">{{ t('regular') }}</option><option value="stock">{{ t('stock') }}</option><option value="weight">{{ t('weight') }}</option>
            </select>
          </label>
          <template v-if="productType !== 'regular'">
            <label v-if="allowed('inventory.read')" class="grid gap-1">{{ t('stockSource') }}
              <select v-model="stockSource" class="pos-input">
                <option value="new">{{ t(id && priorType === productType ? 'stockKeep' : 'stockCreate') }}</option>
                <option value="existing">{{ t('stockLink') }}</option>
                <option v-if="id && priorType !== 'regular'" value="replace">{{ t('stockCreate') }}</option>
              </select>
            </label>
            <div v-if="stockSource === 'existing'" class="shop-fields">
              <label>{{ t('searchStock') }}<input v-model="itemSearch" type="search" class="pos-input" /></label>
              <label>{{ t('stockItem') }}
                <select v-model="itemId" class="pos-input" required>
                  <option value="" disabled>{{ t('stockItem') }}</option>
                  <option v-for="item in eligibleItems" :key="item.id" :value="item.id">{{ displayName(item) }} · {{ t(item.unit) }}</option>
                </select>
              </label>
              <p v-if="selectedItem">
                {{ inventory?.categories.find(category => category.id === selectedItem?.categoryId)?.name }}
                · {{ t('stockPhysical') }} {{ selectedItem.physical }}
                · {{ t('stockReserved') }} {{ selectedItem.reserved }}
                · {{ t('stockAvailable') }} {{ selectedItem.available }}
                <span v-if="allowed('reports.profit.read') && selectedItem.averageCostMicro != null">
                  · {{ t('averageCost') }} {{ money(selectedItem.averageCostMicro / 1_000_000) }}
                </span>
              </p>
            </div>
            <template v-else>
            <div class="catalog-prices">
              <label v-if="productType !== priorType || stockSource === 'replace'" class="grid gap-1">{{ t('stockOpening') }} ({{ t(productType === 'weight' ? 'gram' : 'each') }})
                <input v-model.number="opening" class="pos-input" :aria-label="t('stockOpening')" inputmode="numeric" min="0" max="1000000000" :disabled="busy" />
              </label>
              <label class="grid gap-1">{{ t('stockMinimum') }} ({{ t(productType === 'weight' ? 'gram' : 'each') }})
                <input v-model.number="minimum" class="pos-input" :aria-label="t('stockMinimum')" inputmode="numeric" min="0" max="1000000000" :disabled="busy" />
              </label>
            </div>
            <label v-if="productType === 'stock'" class="grid gap-1">{{ t('stockUnit') }}<input v-model="measureLabel" maxlength="40" class="pos-input" :disabled="busy" /></label>
            </template>
          </template>
          <div class="catalog-prices">
            <label class="grid min-w-0 gap-1">{{ t('price') }} {{ productType === 'weight' ? t('perKg') : '' }}<input v-model="price" :aria-label="t('price')" required inputmode="decimal" dir="ltr" class="pos-input" :disabled="busy" /></label>
            <label class="grid min-w-0 gap-1">{{ t('cost') }} {{ productType === 'weight' ? t('perKg') : '' }}<input v-model="cost" inputmode="decimal" dir="ltr" class="pos-input" :disabled="busy" /></label>
          </div>
          <label class="grid gap-1 text-sm">{{ t('productImage') }}<input type="file" accept="image/png,image/jpeg" class="pos-input" :disabled="busy" @change="selectImage" /></label>
          <div v-if="preview" class="pos-tools">
            <img :src="preview" alt="" class="size-16 rounded-lg object-cover" />
            <button type="button" class="ui-button px-3" :disabled="busy" @click="removeImage">{{ t('removeImage') }}</button>
          </div>
        </template>
        <label class="flex min-h-11 items-center gap-2"><input v-model="active" type="checkbox" :disabled="busy" />{{ t('active') }}</label>
        <p v-if="error" role="alert" class="text-mk-red">{{ t(error) }}</p>
        <div class="pos-tools">
          <button type="submit" class="ui-primary px-4" :disabled="busy || imageBusy">{{ t('save') }}</button>
          <button type="button" class="ui-button px-4" :disabled="busy" @click="editor?.close()">{{ t('dismiss') }}</button>
          <button v-if="id && entryType === 'category'" type="button" class="ui-button px-4 text-mk-red" :disabled="busy" @click="error = undefined; confirmation?.showModal()">{{ t('deleteCategory') }}</button>
        </div>
      </form>
    </dialog>
    <dialog ref="confirmation" class="surface table-dialog" :aria-label="t(entryType === 'product' ? 'deleteProduct' : 'deleteCategory')">
      <div class="pos-form">
        <strong>{{ t('confirmCatalogDelete') }}</strong>
        <p v-if="error" role="alert" class="text-mk-red">{{ t(error) }}</p>
        <div class="pos-tools">
          <button type="button" class="ui-button px-4 text-mk-red" :disabled="busy" @click="deleteEntry">{{ t(entryType === 'product' ? 'deleteProduct' : 'deleteCategory') }}</button>
          <button type="button" class="ui-button px-4" :disabled="busy" @click="confirmation?.close()">{{ t('dismiss') }}</button>
        </div>
      </div>
    </dialog>
  </section>
</template>
