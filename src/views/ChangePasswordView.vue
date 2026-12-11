<script setup lang="ts">
import { inject } from 'vue'
import { ArrowLeft } from '@lucide/vue'
import AuthForm from '../auth/AuthForm.vue'
import { accountRequest } from '../auth/transport'
import { t } from '../localization'

const account = inject(accountRequest)
</script>

<template>
  <section v-if="account" class="mx-auto grid max-w-lg gap-3">
    <RouterLink to="/" class="ui-button w-fit gap-2 px-3">
      <ArrowLeft class="rtl:rotate-180" :size="17" aria-hidden="true" />{{ t('returnHome') }}
    </RouterLink>
    <AuthForm class="surface p-4 sm:p-6" mode="change" :busy="account.processing.value" :error="account.error.value" @submit="account.submit" />
  </section>
</template>
