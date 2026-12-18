import { invoke } from '@tauri-apps/api/core'
import { locale } from '../localization'
import type { Method } from '../pos/transport'

export type Category = { id: string; name: string; translated: string | null; active: boolean }
export type Item = { id: string; name: string; translated: string | null; unit: BaseUnit; categoryId: string | null; notes: string; physical: number; reserved: number; available: number; minimum: number; active: boolean; enabled: boolean; optionalExtra: boolean; extraPriceMinor: number; productId: string | null; packageSize: number; averageCostMicro: number | null }
export const units = ['each', 'bottle', 'can', 'sachet', 'tea_bag', 'g', 'ml'] as const
export type BaseUnit = typeof units[number]
export const purchaseUnits = ['each', 'pack', 'box', 'carton', 'kg', 'g', 'l', 'ml'] as const
export const methods = ['cash', 'card', 'electronic'] as const
export const conditions = ['always', 'dine_in', 'takeaway'] as const
export const adjustmentKinds = ['addition', 'count', 'damage', 'waste', 'expired'] as const
export const cashKinds = ['opening', 'addition', 'withdrawal', 'closing', 'refund'] as const
export type PurchaseLine = { itemId: string; quantity: number; unit: typeof purchaseUnits[number]; packageSize: number; total: number }
export type Inventory = { categories: Category[]; items: Item[] }
export type Ingredient = { itemId: string; quantity: number; condition: typeof conditions[number] }
export type Movement = { kind: string; quantity: number; previous: number; resulting: number; reason: string; recordedAt: string; actor: string | null; cost: number | null }
export type LedgerLine = { name: string; quantity: number; packages: number; unit: typeof purchaseUnits[number]; packageSize: number; amount: number }
export type LedgerRow = { id: string; date: string; amount: number; method: Method; notes: string; cancelledAt: string | null; reason: string | null; categoryId?: string; supplier?: string; reference?: string; name?: string; translated?: string; description?: string; actor?: string; lines?: LedgerLine[] }
export type Ledger = { rows: LedgerRow[]; total: number; categories?: Category[] }
export type Amount = { label: string; amount: number }
export type ProductResult = { name: string; translated: string | null; unit: string; quantity: number; amount: number; cost: number | null; profit: number | null; category: string | null }
export type Cash = { opening: number; received: number; paid: number; expected: number; actual: number | null; difference: number | null; net: number; movements: {date: string; kind: string; amount: number}[] }
export type Dashboard = {
  sales: number; gross: number; discounts: number; count: number; cancelled: number; deleted: number | null;
  purchases: number; expenses: number; previousSales: number; knownCogs: number | null; unknownCosts: number | null; unknownLosses: number | null;
  grossProfit: number | null; netProfit: number | null; waste: number | null; unrecovered: number | null;
  unpaid: number; averageInvoice: number; stockValue: number | null
  stockCategories: { name: string | null; translated: string | null; unit: BaseUnit; physical: number; available: number; count: number }[]
  salesCategories: Amount[]; activity: { action: string; date: string; id: string | null }[]
  trend: Amount[]; methods: Amount[]; modes: Amount[]; products: ProductResult[];
  shop: { available: number; occupied: number; takeaway: number }; stock: Inventory | null; cash: Cash | null;
  recent: { number: number; date: string; status: 'paid' | 'cancelled' | 'deleted'; amount: number }[];
}

export const shop = <T>(request: {type: string} & Record<string, unknown>) => invoke<T>('shop_action', { request })
export const finance = <T>(request: {type: string} & Record<string, unknown>) => shop<T>({ type: 'finance', request })
export const displayName = (value: { name: string; translated?: string | null }) =>
  locale.value === 'en' ? value.translated || value.name : value.name
export const businessDate = (date = new Date()) => [date.getFullYear(), date.getMonth() + 1, date.getDate()].map(number => String(number).padStart(2, '0')).join('-')

export function exportCsv(filename: string, rows: (string | number | null | undefined)[][]) {
  const csv = rows.map(row => row.map(value => {
    const cell = String(value ?? '')
    const plain = typeof value === 'string' && /^[\s]*[=+\-@]/u.test(cell) ? "'" + cell : cell
    return '"' + plain.replaceAll('"', '""') + '"'
  }).join(',')).join('\r\n')
  return invoke<boolean>('shop_export', { filename, csv: '\ufeff' + csv })
}
