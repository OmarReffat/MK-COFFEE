import { invoke } from '@tauri-apps/api/core'
import type { MessageKey } from '../localization'

export type TableStatus = 'available' | 'occupied' | 'outOfService'

export interface CafeTable {
  id: string
  number: number
  name: string
  active: boolean
  outOfService: boolean
  createdAt: string
  updatedAt: string
  orderTotalMinor: number | null
  orderOpenedAt: string | null
}

export type TableAction =
  | { type: 'read' }
  | { type: 'save'; id: string | null; number: number; name: string }
  | { type: 'set_service'; id: string; outOfService: boolean }
  | { type: 'set_active'; id: string; active: boolean }
  | { type: 'delete'; id: string }

export function tableStatus(table: CafeTable): TableStatus {
  if (table.orderOpenedAt) return 'occupied'
  return table.active && !table.outOfService ? 'available' : 'outOfService'
}

export const tableErrorMessages = new Map<unknown, MessageKey>([
  ['locked', 'locked'], ['forbidden', 'forbidden'],
  ['invalid_table_number', 'tableNumberInvalid'], ['duplicate_table_number', 'tableNumberDuplicate'],
  ['invalid_table_name', 'tableNameInvalid'], ['duplicate_table_name', 'tableNameDuplicate'],
  ['unknown_table', 'tableMissing'], ['table_has_history', 'tableHasHistory'],
  ['occupied_table', 'occupiedTable'],
  ['inactive_table', 'tableInactive'],
])

export const requestTables = (request: TableAction) => invoke<CafeTable[]>('table_action', { request })
