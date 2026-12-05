<script setup lang="ts">
import { Coffee, Plus } from '@lucide/vue'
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
    <span class="pos-product-price"><bdi>{{ money(product.priceMinor) }}</bdi><Plus :size="17" aria-hidden="true" /></span>
  </button>
</template>
