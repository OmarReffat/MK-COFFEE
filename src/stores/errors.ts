import { defineStore } from 'pinia'
import { shallowRef } from 'vue'
import type { MessageKey } from '../localization'

export const errorMessages = {
  APP_UNEXPECTED: 'unexpectedError',
  APP_NAVIGATION_FAILED: 'navigationError',
} satisfies Record<string, MessageKey>

type ErrorSource = 'vue' | 'router' | 'window' | 'promise'
type AppError =
  | Readonly<{ code: 'APP_NAVIGATION_FAILED'; source: 'router' }>
  | Readonly<{ code: 'APP_UNEXPECTED'; source: Exclude<ErrorSource, 'router'> }>

export const useErrorStore = defineStore('errors', () => {
  const current = shallowRef<AppError | null>(null)

  function report(source: ErrorSource) {
    // The source is controlled by the handler. Exception objects never enter the store.
    current.value = source === 'router'
      ? { code: 'APP_NAVIGATION_FAILED', source }
      : { code: 'APP_UNEXPECTED', source }
    return current.value.code
  }

  function dismiss() {
    current.value = null
  }

  return { current, report, dismiss }
})
