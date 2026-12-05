<script setup lang="ts">
import { ClipboardList, Plus } from '@lucide/vue'
import { onMounted, ref } from 'vue'
import { useRoute } from 'vue-router'
import { t } from '../localization'
import { money, posAction, timestamp } from '../pos/transport'
import type { Order } from '../pos/transport'
import { useRequest } from '../pos/useRequest'

const route = useRoute()
const { busy, error, run } = useRequest()
const orders = ref<Order[]>()
function load() {
  void run(() => posAction<Order[]>({ type: 'open_orders' }), records => { orders.value = records })
}
onMounted(load)
</script>

<template>
  <section class="pos-workspace">
    <header class="pos-heading">
      <h1 class="pos-title"><ClipboardList :size="23" aria-hidden="true" />{{ t('openOrders') }}</h1>
      <RouterLink to="/pos" class="ui-primary gap-2 px-3"><Plus :size="18" aria-hidden="true" />{{ t('takeaway') }}</RouterLink>
    </header>
    <p v-if="route.query.saved" role="status" class="text-mk-green">{{ t('orderSaved') }}</p>
    <p v-if="busy" role="status">{{ t('working') }}</p>
    <p v-if="error" role="alert" class="text-mk-red">{{ t(error) }}</p>
    <button v-if="error" type="button" class="ui-button w-fit px-3" @click="load">{{ t('retry') }}</button>
    <p v-if="orders && !orders.length" class="surface p-5 text-mk-muted">{{ t('noOpenOrders') }}</p>
    <ul v-else-if="orders" class="pos-history">
      <li v-for="order in orders" :key="order.id" class="surface">
        <RouterLink class="pos-history-row" :to="{ path: '/pos', query: { order: order.id } }">
          <span><strong>{{ order.tableName ?? t('takeaway') }}</strong><small>{{ timestamp(order.openedAt) }}</small></span>
          <span><strong><bdi>{{ money(order.totals.totalMinor) }}</bdi></strong><small>{{ t('displayOrder') }}</small></span>
        </RouterLink>
      </li>
    </ul>
  </section>
</template>
