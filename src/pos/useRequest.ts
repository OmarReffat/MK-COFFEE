import { onUnmounted, ref } from 'vue'
import type { MessageKey } from '../localization'
import { posError } from './transport'

export function useRequest() {
  const busy = ref(false)
  const error = ref<MessageKey>()
  let mounted = true
  onUnmounted(() => { mounted = false })

  async function run<T>(action: () => Promise<T>, success: (value: T) => void) {
    if (busy.value) return
    busy.value = true
    error.value = undefined
    try {
      const value = await action()
      if (mounted) success(value)
    } catch (cause) {
      if (mounted) error.value = posError(cause)
    } finally {
      if (mounted) busy.value = false
    }
  }

  return { busy, error, run }
}
