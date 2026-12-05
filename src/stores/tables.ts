import { defineStore } from 'pinia'
import { ref } from 'vue'
import { requestTables, tableErrorMessages } from '../tables/transport'
import type { CafeTable, TableAction } from '../tables/transport'
import type { MessageKey } from '../localization'

export const useTables = defineStore('tables', () => {
  const rows = ref<CafeTable[]>([])
  const busy = ref(false)
  const loaded = ref(false)
  let generation = 0

  async function run(action: TableAction): Promise<MessageKey | undefined> {
    if (busy.value) return 'working'
    busy.value = true
    const current = generation
    try {
      const result = await requestTables(action)
      if (generation === current) {
        rows.value = result
        loaded.value = true
      }
    } catch (error) {
      return tableErrorMessages.get(error) ?? 'databaseUnavailable'
    } finally {
      if (generation === current) busy.value = false
    }
  }

  function reset() {
    generation++
    rows.value = []
    busy.value = false
    loaded.value = false
  }

  return { rows, busy, loaded, run, reset }
})
