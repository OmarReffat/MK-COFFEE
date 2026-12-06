<script setup lang="ts">
import { Coffee, Plus } from '@lucide/vue'
import { t } from '../localization'
import { money, productName } from '../pos/transport'
import type { Product } from '../pos/transport'

defineProps<{ product: Product; disabled?: boolean }>()
</script>

<template>
  <button type="button" class="surface pos-product" :disabled="disabled">
    <span class="pos-product-media">
      <img v-if="product.image" :src="product.image" alt="" loading="lazy" />
      <Coffee v-else :size="38" :stroke-width="1.25" aria-hidden="true" />
    </span>
    <span class="pos-product-name"><bdi>{{ productName(product) }}</bdi></span>
    <span class="pos-product-price"><span><bdi>{{ money(product.priceMinor) }}</bdi> <small v-if="product.productType === 'weight'">{{ t('perKg') }}</small></span><Plus :size="17" aria-hidden="true" /></span>
    <span v-if="product.stock" class="block px-2 pb-2 text-xs" :class="product.stock.available <= product.stock.minimum ? 'text-mk-red' : 'text-mk-green'">
      {{ t(product.stock.available === 0 ? 'stockEmpty' : product.stock.available <= product.stock.minimum ? 'stockLow' : 'stockAvailable') }}
      · {{ product.stock.available }} {{ product.productType === 'weight' ? t('gram') : product.stock.measureLabel || t('each') }}
    </span>
  </button>
</template>
