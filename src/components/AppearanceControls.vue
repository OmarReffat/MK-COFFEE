<script setup lang="ts">
import { Moon, Sun } from '@lucide/vue'
import { locale, t } from '../localization'
import { useAppearance } from '../stores/appearance'

const appearance = useAppearance()
</script>

<template>
  <div class="flex shrink-0 gap-1.5">
    <button
      type="button"
      class="ui-button min-w-11 px-2.5 text-sm font-bold"
      :title="t('language')"
      :aria-label="t('language') + ': ' + t(locale === 'ar' ? 'english' : 'arabic')"
      @click="appearance.toggleLanguage()"
    >
      <span v-if="locale === 'ar'" lang="en">EN</span>
      <span v-else lang="ar">ع</span>
    </button>
    <button
      type="button"
      class="ui-button size-11"
      :title="t(appearance.theme === 'light' ? 'themeDark' : 'themeLight')"
      :aria-label="t(appearance.theme === 'light' ? 'themeDark' : 'themeLight')"
      @click="appearance.toggleTheme()"
    >
      <component :is="appearance.theme === 'light' ? Moon : Sun" :size="18" aria-hidden="true" />
    </button>
  </div>
</template>
