import { defineStore } from 'pinia'
import { watchEffect } from 'vue'
import { locale, setLocale } from '../localization'

type Theme = 'light' | 'dark'

function readPreference(key: string) {
  try {
    return localStorage.getItem('mk-coffee.' + key)
  } catch {
    return null
  }
}

function savePreference(key: string, value: string) {
  try {
    localStorage.setItem('mk-coffee.' + key, value)
  } catch {
    // Appearance remains usable when browser storage is unavailable.
  }
}

export const useAppearance = defineStore('appearance', {
  state: () => ({ theme: (readPreference('theme') === 'dark' ? 'dark' : 'light') as Theme }),
  actions: {
    toggleTheme() {
      this.theme = this.theme === 'dark' ? 'light' : 'dark'
      savePreference('theme', this.theme)
    },
    toggleLanguage() {
      setLocale(locale.value === 'ar' ? 'en' : 'ar')
      savePreference('language', locale.value)
    },
  },
})

export function syncAppearance(appearance: ReturnType<typeof useAppearance>) {
  if (readPreference('language') === 'en') setLocale('en')
  watchEffect(() => { document.documentElement.dataset.theme = appearance.theme })
}
