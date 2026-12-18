<script setup lang="ts">
import { Armchair, CircleCheck, CircleMinus, Clock3, LayoutGrid, Plus } from '@lucide/vue'
import { computed, inject, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { canAccess } from '../auth/permissions'
import TableCard from '../components/TableCard.vue'
import { t } from '../localization'
import type { MessageKey } from '../localization'
import { useTables } from '../stores/tables'
import { tableStatus } from '../tables/transport'
import type { CafeTable, TableAction, TableStatus } from '../tables/transport'

const tableStore = useTables()
const allowed = inject(canAccess, () => false)
const canConfigure = computed(() => allowed('tables.configure'))
const route = useRoute()
const router = useRouter()
const statusCards = [
  { key: 'total', label: 'totalTables', icon: LayoutGrid },
  { key: 'available', label: 'available', icon: CircleCheck },
  { key: 'occupied', label: 'occupied', icon: Clock3 },
  { key: 'outOfService', label: 'outOfService', icon: CircleMinus },
] as const
const totals = computed(() => {
  const counts: Record<TableStatus | 'total', number> = { total: tableStore.rows.length, available: 0, occupied: 0, outOfService: 0 }
  for (const table of tableStore.rows) counts[tableStatus(table)]++
  return counts
})
const filter = ref<TableStatus | 'total'>('total')
const visibleTables = computed(() => tableStore.rows.filter(table => route.query.record ? table.id === route.query.record : filter.value === 'total' || tableStatus(table) === filter.value))
const error = ref<MessageKey>()
const dialogError = ref<MessageKey>()
const dialog = ref<HTMLDialogElement | null>(null)
const opener = ref<HTMLElement | null>(null)
const heading = ref<HTMLElement | null>(null)
const selected = ref<CafeTable>()
const mode = ref<'actions' | 'form' | 'confirm'>('actions')
const confirmation = ref<'delete' | 'deactivate'>()
const number = ref('')
const name = ref('')
const dialogOpen = ref(false)
let mounted = true

const title = computed<MessageKey>(() => {
  if (mode.value === 'confirm') return confirmation.value === 'delete' ? 'deleteTable' : 'deactivateTable'
  if (mode.value === 'form') return selected.value ? 'editTable' : 'addTable'
  return 'tableActions'
})
const invalidNumber = computed(() => dialogError.value === 'tableNumberDuplicate' || dialogError.value === 'tableNumberInvalid')
const invalidName = computed(() => dialogError.value === 'tableNameDuplicate' || dialogError.value === 'tableNameInvalid')

async function load() {
  error.value = await tableStore.run({ type: 'read' })
}

async function open(event: MouseEvent, table?: CafeTable) {
  if (dialogOpen.value || tableStore.busy) return
  opener.value = event.currentTarget as HTMLElement
  selected.value = table
  number.value = table ? String(table.number) : ''
  name.value = table?.name ?? ''
  mode.value = table ? 'actions' : 'form'
  dialogError.value = undefined
  dialogOpen.value = true
  const failure = await router.push({ query: { ...route.query, tableDialog: 'open' } })
  if (failure || !mounted) {
    dialogOpen.value = false
    return
  }
  dialog.value?.showModal()
}

function clearDialogQuery() {
  const query = { ...route.query }
  delete query.tableDialog
  void router.replace({ query })
}

function close() {
  if (dialogOpen.value) router.back()
}

watch(() => route.query.tableDialog, (value) => {
  if (value && !dialogOpen.value) clearDialogQuery()
  if (!value && dialogOpen.value) {
    dialog.value?.close()
    dialogOpen.value = false
    if (opener.value?.isConnected) opener.value.focus()
    else heading.value?.focus()
  }
})
watch(mode, async () => {
  await nextTick()
  dialog.value?.querySelector<HTMLElement>('[data-dialog-focus]')?.focus()
})

function confirm(action: 'delete' | 'deactivate') {
  dialogError.value = undefined
  confirmation.value = action
  mode.value = 'confirm'
}

async function apply(action: TableAction) {
  if (tableStore.busy) return
  dialogError.value = undefined
  const failure = await tableStore.run(action)
  if (!mounted) return
  if (!dialogOpen.value) {
    error.value = failure
    return
  }
  if (failure) {
    if (failure === 'tableHasHistory') mode.value = 'actions'
    dialogError.value = failure
    await nextTick()
    dialog.value?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus()
  } else {
    close()
  }
}

function save() {
  const digits = number.value.trim().replace(/[٠-٩۰-۹]/g, digit => String(digit.charCodeAt(0) & 15))
  const value = Number(digits)
  if (!/^\d+$/.test(digits) || !Number.isInteger(value) || value < 1 || value > 2147483647) {
    dialogError.value = 'tableNumberInvalid'
  } else if (!name.value.trim() || [...name.value.trim()].length > 80) {
    dialogError.value = 'tableNameInvalid'
  } else {
    void apply({ type: 'save', id: selected.value?.id ?? null, number: value, name: name.value })
    return
  }
  void nextTick(() => dialog.value?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus())
}

onMounted(() => {
  if (route.query.tableDialog) clearDialogQuery()
  void load()
})
onUnmounted(() => {
  mounted = false
  tableStore.reset()
})
</script>

<template>
  <section class="tables-workspace" :aria-busy="tableStore.busy">
    <header class="flex flex-wrap items-center justify-between gap-3">
      <div class="flex items-center gap-3">
        <span class="module-icon size-10"><Armchair :size="22" aria-hidden="true" /></span>
        <h1 ref="heading" tabindex="-1" class="text-2xl font-black sm:text-3xl">{{ t('tables') }}</h1>
      </div>
      <button v-if="canConfigure && tableStore.loaded" type="button" class="ui-primary gap-2 px-3" :disabled="tableStore.busy" @click="open($event)">
        <Plus :size="19" aria-hidden="true" />{{ t('addTable') }}
      </button>
    </header>

    <p v-if="route.query.saved" role="status" class="text-mk-green">{{ t('orderSaved') }}</p>
    <p v-if="error" class="surface p-3 text-mk-red" role="alert">{{ t(error) }}</p>
    <button v-if="error && !tableStore.loaded" type="button" class="ui-button w-fit px-4" :disabled="tableStore.busy" @click="load">{{ t('retry') }}</button>
    <p v-if="tableStore.busy && !tableStore.loaded" class="surface p-4" role="status">{{ t('working') }}</p>

    <template v-if="tableStore.loaded">
      <div class="table-summary" role="group" :aria-label="t('tableStatusFilter')">
        <button v-for="item in statusCards" :key="item.key" type="button" class="surface table-filter"
          :data-status="item.key" :aria-pressed="filter === item.key" @click="filter = item.key">
          <span class="table-filter-label"><component :is="item.icon" :size="18" aria-hidden="true" />{{ t(item.label) }}</span>
          <strong>{{ totals[item.key] }}</strong>
        </button>
      </div>

      <RouterLink v-if="route.query.record" to="/tables" class="ui-button w-fit px-3">{{ t('totalTables') }}</RouterLink>
      <ul v-if="visibleTables.length" class="table-grid">
        <li v-for="table in visibleTables" :key="table.id" class="min-w-0">
          <TableCard :table="table" :sell="allowed('pos.sell')" :actionable="table.active || canConfigure" :disabled="tableStore.busy" @manage="open($event, table)" />
        </li>
      </ul>
      <p v-else class="surface p-5 text-mk-muted" role="status">{{ t(filter === 'total' ? 'noTables' : 'noTablesInFilter') }}</p>
    </template>

    <dialog ref="dialog" class="table-dialog surface" aria-labelledby="table-dialog-title" @cancel.prevent="close">
      <div class="grid gap-4 p-4 sm:p-5">
        <div>
          <h2 id="table-dialog-title" class="text-xl font-black">{{ t(title) }}</h2>
          <p v-if="selected" class="break-words text-mk-muted"><bdi>{{ selected.name }}</bdi> · <bdi>#{{ selected.number }}</bdi></p>
        </div>

        <p v-if="dialogError && !invalidNumber && !invalidName" role="alert" class="text-sm font-bold text-mk-red">{{ t(dialogError) }}</p>

        <form v-if="mode === 'form'" class="grid gap-3" novalidate @submit.prevent="save">
          <label class="grid gap-1 font-bold">
            {{ t('tableNumber') }}
            <input v-model="number" data-dialog-focus autofocus required inputmode="numeric" dir="ltr"
              class="min-h-11 rounded-lg px-3" :aria-invalid="invalidNumber" :aria-describedby="invalidNumber ? 'table-number-error' : undefined"
              :disabled="tableStore.busy" @input="dialogError = undefined" />
            <span v-if="invalidNumber && dialogError" id="table-number-error" role="alert" class="text-sm text-mk-red">{{ t(dialogError) }}</span>
          </label>
          <label class="grid gap-1 font-bold">
            {{ t('displayName') }}
            <input v-model="name" required dir="auto" class="min-h-11 rounded-lg px-3" :aria-invalid="invalidName"
              :aria-describedby="invalidName ? 'table-name-error' : undefined" :disabled="tableStore.busy" @input="dialogError = undefined" />
            <span v-if="invalidName && dialogError" id="table-name-error" role="alert" class="text-sm text-mk-red">{{ t(dialogError) }}</span>
          </label>
          <div class="flex flex-wrap gap-2">
            <button type="submit" class="ui-primary px-4" :disabled="tableStore.busy">{{ t('save') }}</button>
            <button type="button" class="ui-button px-4" @click="close">{{ t('dismiss') }}</button>
          </div>
        </form>

        <template v-else-if="mode === 'confirm' && selected">
          <p>{{ t(confirmation === 'delete' ? 'deleteTableConfirm' : 'deactivateTableConfirm') }}</p>
          <div class="flex flex-wrap gap-2">
            <button type="button" data-dialog-focus class="ui-button px-4" :disabled="tableStore.busy" @click="mode = 'actions'">{{ t('backToTableActions') }}</button>
            <button v-if="confirmation === 'delete'" type="button" class="ui-button px-4 font-bold text-mk-red" :disabled="tableStore.busy" @click="apply({ type: 'delete', id: selected.id })">{{ t('deleteTable') }}</button>
            <button v-else type="button" class="ui-primary px-4" :disabled="tableStore.busy" @click="apply({ type: 'set_active', id: selected.id, active: false })">{{ t('deactivateTable') }}</button>
          </div>
        </template>

        <div v-else-if="selected" class="grid gap-2">
          <button v-if="selected.active && !selected.orderOpenedAt" type="button" autofocus class="ui-primary px-4" :disabled="tableStore.busy"
            @click="apply({ type: 'set_service', id: selected.id, outOfService: !selected.outOfService })">
            {{ t(selected.outOfService ? 'returnTableToService' : 'takeTableOutOfService') }}
          </button>
          <template v-if="canConfigure">
            <button type="button" data-dialog-focus class="ui-button px-4" :disabled="tableStore.busy" @click="mode = 'form'">{{ t('editTable') }}</button>
            <button v-if="selected.active && !selected.orderOpenedAt" type="button" class="ui-button px-4" :disabled="tableStore.busy" @click="confirm('deactivate')">{{ t('deactivateTable') }}</button>
            <button v-else-if="!selected.active" type="button" class="ui-primary px-4" :disabled="tableStore.busy" @click="apply({ type: 'set_active', id: selected.id, active: true })">{{ t('reactivateTable') }}</button>
            <button v-if="!selected.orderOpenedAt" type="button" class="ui-button px-4 font-bold text-mk-red" :disabled="tableStore.busy" @click="confirm('delete')">{{ t('deleteTable') }}</button>
          </template>
          <button type="button" class="ui-button px-4" @click="close">{{ t('dismiss') }}</button>
        </div>
        <p v-if="tableStore.busy" role="status">{{ t('working') }}</p>
      </div>
    </dialog>
  </section>
</template>
