import { defineStore } from 'pinia'
import { ref } from 'vue'

export const useErrorStore = defineStore('errors', () => {
  const message = ref<string | null>(null)

  function reportUnexpected() {
    message.value = 'حدث خطأ غير متوقع. حاول العودة إلى الصفحة الرئيسية أو أعد فتح التطبيق.'
  }

  function dismiss() {
    message.value = null
  }

  return { message, reportUnexpected, dismiss }
})
