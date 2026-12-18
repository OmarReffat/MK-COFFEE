<script setup lang="ts">
import { t } from '../localization'
import { money } from '../pos/transport'
import type { Totals } from '../pos/transport'

defineProps<{ totals: Totals }>()
</script>

<template>
  <dl class="pos-totals">
    <div><dt>{{ t('subtotal') }}</dt><dd><bdi>{{ money(totals.subtotalMinor) }}</bdi></dd></div>
    <div><dt>{{ t('discount') }}</dt><dd><bdi>{{ money(totals.discountMinor) }}</bdi></dd></div>
    <div class="pos-total"><dt>{{ t('finalTotal') }}</dt><dd><bdi>{{ money(totals.totalMinor) }}</bdi></dd></div>
  </dl>
</template>
