import { invoke } from '@tauri-apps/api/core'
import { locale, t } from '../localization'
import type { Balance, ProductType, StockConfig } from '../inventory/transport'
import type { MessageKey } from '../localization'

export type Category = { id: string; name: string; active: boolean }
export type Product = {
  id: string; name: string; translatedName: string | null; categoryId: string
  priceMinor: number; costMinor?: number; image: string | null; active: boolean
  createdAt: string; updatedAt: string
  productType: ProductType; stock?: Balance | null
}
export type Catalog = { categories: Category[]; products: Product[] }
export type ImageEdit = { type: 'keep' | 'remove' } | { type: 'replace'; data: string }
export type CatalogAction =
  | { type: 'read' | 'manage' }
  | { type: 'save_category'; id: string | null; name: string; active: boolean }
  | { type: 'save_new_stock_product'; product: Extract<CatalogAction, { type: 'save_product' }> }
  | { type: 'save_linked_product'; product: Extract<CatalogAction, { type: 'save_product' }>; itemId: string; weighed: boolean }
  | { type: 'delete_category' | 'delete_product'; id: string }
  | { type: 'save_product'; id: string | null; name: string; translatedName: string | null; categoryId: string; priceMinor: number; costMinor: number | null; active: boolean; image: ImageEdit; stock?: StockConfig }

export type Totals = { subtotalMinor: number; discountMinor: number; totalMinor: number }
export type Line = { productId: string | null; name: string; translatedName: string | null; quantity: number; unitPriceMinor: number; totalMinor: number; measure?: 'unit' | 'gram' }
export type DiscountKind = 'none' | 'fixed' | 'percent'
export type Method = 'cash' | 'card' | 'electronic'
export type OrderExtra = { id: string; name: string; unit: import('../shop/transport').BaseUnit; quantity: number; unitPriceMinor: number }
export type Order = {
  id: string; tableId: string | null; tableName: string | null; tableNumber: number | null
  openedAt: string; note: string; revision: number; discountKind: DiscountKind; discountValue: number
  lines: Line[]; extras?: OrderExtra[]; totals: Totals
}
export type InvoiceStatus = 'paid' | 'cancelled' | 'deleted'
export type InvoiceSummary = { status?: InvoiceStatus; number: number; issuedAt: string; cashierName: string; tableNumber: number | null; tableName: string | null; method: Method | 'monthly'; totalMinor: number }
export type Invoice = InvoiceSummary & Totals & { receivedMinor: number | null; changeMinor: number | null; lines: Line[]; administration?: InvoiceEvent[] }
type Revision = { id: string; revision: number }
export type PosAction =
  | { type: 'view'; tableId: string | null; orderId: string | null }
  | { type: 'open_orders' }
  | ({ type: 'line' | 'availability'; tableId: string | null; productId: string; quantity: number } & Revision)
  | { type: 'extra_options' }
  | ({ type: 'extra'; itemId: string; quantity: number } & Revision)
  | ({ type: 'fulfillment'; tableId: string | null } & Revision)
  | ({ type: 'note'; note: string } & Revision)
  | ({ type: 'discount'; kind: DiscountKind; value: number } & Revision)
  | ({ type: 'cancel'; reason: string } & Revision)
  | ({ type: 'monthly_checkout'; userId: string } & Revision)
  | ({ type: 'monthly_quote' } & Revision)
  | ({ type: 'checkout'; method: Method; receivedMinor: number | null } & Revision)
  | { type: 'invoice'; number: number }
  | { type: 'invoices'; number: number | null; date: string | null; method: Method | null; before: number | null }

export const catalogAction = (request: CatalogAction) => invoke<Catalog>('catalog_action', { request })
export const posAction = <T>(request: PosAction) => invoke<T>('pos_action', { request })
export const printReceipt = (number: number) => invoke<void>('print_receipt', { number })

const messages = new Map<unknown, MessageKey>([
  ['missing_cost', 'missingMonthlyCost'], ['invalid_profile', 'shopInvalid'], ['invalid_stock', 'invalidStock'], ['insufficient_stock', 'insufficientStock'], ['stock_type_locked', 'stockTypeLocked'],
  ['invalid_credentials', 'invalidCredentials'],
  ['locked', 'locked'], ['forbidden', 'forbidden'], ['invalid_catalog', 'invalidCatalog'], ['catalog_in_use', 'catalogInUse'],
  ['invalid_image', 'invalidImage'], ['product_unavailable', 'productUnavailable'], ['occupied_table', 'occupiedTable'],
  ['inactive_table', 'tableInactive'], ['order_missing', 'orderMissing'], ['order_closed', 'orderClosed'],
  ['stale_order', 'staleOrder'], ['empty_order', 'emptyOrder'], ['invalid_quantity', 'invalidQuantity'], ['extra_limit', 'extraLimit'],
  ['invalid_discount', 'invalidDiscount'], ['invalid_payment', 'invalidPayment'], ['insufficient_cash', 'insufficientCash'],
  ['invalid_reason', 'invalidReason'], ['invalid_filter', 'invalidFilter'], ['total_limit', 'totalLimit'],
  ['print_unavailable', 'printUnavailable'],
])
export function posError(error: unknown): MessageKey {
  return messages.get(error) ?? 'databaseUnavailable'
}

export function money(minor: number, language = locale.value) {
  return new Intl.NumberFormat(language === 'ar' ? 'ar-EG' : 'en-EG', {
    style: 'currency', currency: 'EGP', currencyDisplay: 'code',
  }).format(minor / 100)
}

export function timestamp(value: string, language = locale.value) {
  return new Intl.DateTimeFormat(language === 'ar' ? 'ar-EG' : 'en-EG', {
    dateStyle: 'short', timeStyle: 'short',
  }).format(new Date(value))
}

export function parseMinor(input: string): number | null {
  const normalized = input.trim().replace(/[٠-٩۰-۹]/g, digit => String(digit.charCodeAt(0) & 15)).replace(/[٫,]/g, '.')
  if (!/^\d+(?:\.\d{1,2})?$/.test(normalized)) return null
  const [whole = '', fraction = ''] = normalized.split('.')
  const result = Number(whole + fraction.padEnd(2, '0'))
  return Number.isSafeInteger(result) && result <= 9_000_000_000_000 ? result : null
}

export const minorInput = (value: number) => (value / 100).toFixed(2)
export const productName = (product: { name: string; translatedName: string | null }, language = locale.value) =>
  language === 'en' && product.translatedName ? product.translatedName : product.name

export const normalizedDigits = (input: string) => input.trim().replace(/[٠-٩۰-۹]/g, digit => String(digit.charCodeAt(0) & 15)).replace(/[٫,]/g, '.')

export function parseWeight(input: string, inKilograms: boolean): number | null {
  const text = normalizedDigits(input)
  const pattern = inKilograms ? /^\d+(?:\.\d{1,3})?$/ : /^\d+$/
  if (!pattern.test(text)) return null
  const [whole = '', fraction = ''] = text.split('.')
  const grams = Number(inKilograms ? whole + fraction.padEnd(3, '0') : whole)
  return Number.isSafeInteger(grams) && grams > 0 && grams <= 1_000_000 ? grams : null
}

type InvoiceEvent = { action: 'cancel' | 'delete'; actorName: string; reason: string; restoredStock: boolean; financialReversalMinor: number; recordedAt: string }
export type ReversePreview = { financialReversalMinor: number; items: { name: string; quantity: number; measure: 'unit' | 'gram' | 'ml'; direct?: boolean }[] }
type InvoiceAdminAction = { type: 'preview' | 'deleted_invoice'; number: number }
  | { type: 'deleted_history'; before: number | null }
  | { type: 'reverse_direct'; number: number; delete: boolean; reason: string }
  | { type: 'reverse'; number: number; delete: boolean; restoreStock: boolean; reason: string }
export const invoiceAdmin = <T>(request: InvoiceAdminAction, password?: string) =>
  invoke<T>('invoice_admin_action', { request, password: password ?? null })
export const netSales = () => invoke<number>('net_sales')
export const invoiceStatusMessage = (status?: InvoiceStatus): MessageKey =>
  status === 'deleted' ? 'invoiceDeleted' : status === 'cancelled' ? 'invoiceCancelled' : 'invoicePaid'

export function saleQuantity(line: Pick<Line, 'quantity' | 'measure'>) {
  if (line.measure !== 'gram') return String(line.quantity)
  if (line.quantity < 1000) return line.quantity + ' ' + t('gram')
  return new Intl.NumberFormat(locale.value, { maximumFractionDigits: 3 }).format(line.quantity / 1000) + ' ' + t('kilogram')
}
