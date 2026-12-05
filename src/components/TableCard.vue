<script setup lang="ts">
import { Armchair, Ellipsis } from '@lucide/vue'
import { computed } from 'vue'
import { t } from '../localization'
import { tableStatus } from '../tables/transport'
import type { CafeTable } from '../tables/transport'

const props = defineProps<{ table: CafeTable; actionable: boolean; disabled: boolean }>()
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
    <h2 class="table-card-name"><bdi>{{ table.name }}</bdi></h2>
    <div class="table-card-footer">
      <span class="table-status" :data-status="status"><span aria-hidden="true"></span>{{ t(status) }}</span>
      <small v-if="!table.active" class="text-mk-muted">{{ t('inactiveTableLabel') }}</small>
      <slot name="order-summary" />
    </div>
  </article>
</template>
