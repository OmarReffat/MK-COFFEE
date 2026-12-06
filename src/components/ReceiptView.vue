<script setup lang="ts">
import { t } from '../localization'
import { invoiceStatusMessage, money, productName, timestamp } from '../pos/transport'
import type { Invoice } from '../pos/transport'

defineProps<{ invoice: Invoice; width: '58' | '80' }>()
</script>

<template>
  <article class="receipt" :data-width="width">
    <header>
      <h2 dir="ltr">MK COFFEE</h2>
      <p>{{ t('invoiceNumber') }} <bdi>#{{ invoice.number }}</bdi></p>
      <p>{{ timestamp(invoice.issuedAt) }}</p>
      <strong v-if="invoice.status && invoice.status !== 'paid'">{{ t(invoiceStatusMessage(invoice.status)) }}</strong>
      <p>{{ t('invoiceCashier') }} · <bdi>{{ invoice.cashierName }}</bdi></p>
      <p v-if="invoice.tableNumber"><bdi>#{{ invoice.tableNumber }}</bdi> · <bdi>{{ invoice.tableName }}</bdi></p>
      <p v-else>{{ t('takeaway') }}</p>
    </header>
    <ul class="receipt-lines">
      <li v-for="(line, index) in invoice.lines" :key="index">
        <strong><bdi>{{ productName(line) }}</bdi></strong>
        <div><span><bdi>{{ line.quantity }} {{ line.measure === 'gram' ? t('gram') : '' }} × {{ money(line.unitPriceMinor) }} {{ line.measure === 'gram' ? t('perKg') : '' }}</bdi></span><bdi>{{ money(line.totalMinor) }}</bdi></div>
      </li>
    </ul>
    <dl>
      <div><dt>{{ t('subtotal') }}</dt><dd><bdi>{{ money(invoice.subtotalMinor) }}</bdi></dd></div>
      <div><dt>{{ t('discount') }}</dt><dd><bdi>{{ money(invoice.discountMinor) }}</bdi></dd></div>
      <div class="receipt-due"><dt>{{ t('finalTotal') }}</dt><dd><bdi>{{ money(invoice.totalMinor) }}</bdi></dd></div>
      <div><dt>{{ t('paymentMethod') }}</dt><dd>{{ t(invoice.method) }}</dd></div>
      <div v-if="invoice.receivedMinor !== null"><dt>{{ t('cashReceived') }}</dt><dd><bdi>{{ money(invoice.receivedMinor) }}</bdi></dd></div>
      <div v-if="invoice.changeMinor !== null"><dt>{{ t('changeDue') }}</dt><dd><bdi>{{ money(invoice.changeMinor) }}</bdi></dd></div>
    </dl>
  </article>
</template>
