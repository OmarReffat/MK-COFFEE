<script setup lang="ts">
import { money, timestamp } from '../pos/transport'
import { Armchair, Ellipsis } from '@lucide/vue'
import { computed } from 'vue'
import { t } from '../localization'
import { tableStatus } from '../tables/transport'
import type { CafeTable } from '../tables/transport'

const props = defineProps<{ table: CafeTable; actionable: boolean; disabled: boolean; sell: boolean }>()
defineEmits<{ manage: [event: MouseEvent] }>()
const status = computed(() => tableStatus(props.table))
</script>

<template>
  <article class="surface table-card" :data-status="status">
    <div class="table-card-top">
      <span class="table-card-icon"><Armchair :size="23" aria-hidden="true" /></span>
      <bdi class="text-sm font-bold text-mk-muted">#{{ table.number }}</bdi>
      <button v-if="actionable" type="button" class="table-card-control" :disabled="disabled"
        :aria-label="t('tableActions') + ' — ' + table.name" @click="$emit('manage', $event)">
        <Ellipsis :size="21" aria-hidden="true" />
      </button>
    </div>
    <h2 class="table-card-name">
      <RouterLink v-if="sell && status !== 'outOfService'" :to="{ path: '/pos', query: { table: table.id } }" class="pos-table-link"><bdi>{{ table.name }}</bdi></RouterLink>
      <bdi v-else>{{ table.name }}</bdi>
    </h2>
    <div class="table-card-footer">
      <span class="table-status" :data-status="status"><span aria-hidden="true"></span>{{ t(status) }}</span>
      <small v-if="!table.active" class="text-mk-muted">{{ t('inactiveTableLabel') }}</small>
      <bdi v-if="sell && table.orderTotalMinor != null" class="text-sm font-bold">{{ money(table.orderTotalMinor) }}</bdi>
      <small v-if="sell && table.orderOpenedAt" class="basis-full text-mk-muted">{{ timestamp(table.orderOpenedAt) }}</small>
    </div>
  </article>
</template>
