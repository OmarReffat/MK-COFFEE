import { invoke } from '@tauri-apps/api/core'
import type { MessageKey } from '../localization'

export interface Pack { id: string; name: string; parentId: string | null; parentCount: number; baseFactor: number }
export interface Addon { materialId: string; name: string; baseUnit: string; portionMicros: number; priceMinor: number; autoDeduct: boolean }
export interface WasteRecord { id: string; name: string; unit: string; quantityMicros: number; reason: string; actorName: string; costMinor: number; time: string }
export interface Material { id: string; name: string; discrete: boolean; stockMicros: number; valueMinor: number; packs: Pack[]; addon?: Addon | null }
export interface Product { variantId: string; name: string; unit: string; priceMinor: number; autoDeduct: boolean }
export interface Ingredient { packId: string; quantityMicros: number }
export interface ProductDetail extends Product { manualCostMinor: number; extraCostMinor:number; ingredients: Ingredient[] }
export interface Purchase { id: string; name: string; supplier: string; quantityMicros: number; packName: string; packQuantityMicros: number; totalMinor: number }
export interface Expense { id: string; name: string; amountMinor: number }
export interface Invoice { id: string; time: string; totalMinor: number; reversalOf: string | null; reversed: boolean; items: { name: string; unit: string | null; quantityMicros: number; totalMinor: number; isAddon?: boolean }[] }
export interface SalesReport { salesMinor: number; invoices: Invoice[] }
export interface ProfitReport { salesMinor: number; cogsMinor: number; expensesMinor: number; wasteMinor: number; addonSalesMinor: number; addonCostMinor: number; purchasesMinor: number; grossMinor: number; netMinor: number; cashFlowMinor: number; estimatedLines: number; unknownCostLines: number }

export type Action =
  | {type:'inventory'|'catalog'|'product_details'|'addons'}
  | {type:'configure_addon';materialId:string;enabled:boolean;portionMicros:number;priceMinor:number;autoDeduct:boolean}
  | {type:'waste';packId:string;quantityMicros:number;reason:string;date:string}
  | {type:'waste_records';date:string}
  | {type:'add_material';name:string;baseUnit:string;discrete:boolean}
  | {type:'add_pack';parentId:string;name:string;count:number}
  | {type:'opening'|'issue';packId:string;quantityMicros:number;totalMinor?:number}
  | {type:'purchase';packId:string;quantityMicros:number;totalMinor:number;supplier:string;date:string}
  | {type:'purchases'|'expenses'|'sales_report'|'profit_report';date:string}
  | {type:'save_product';variantId:string|null;name:string;unit:string;priceMinor:number;manualCostMinor:number;extraCostMinor:number;autoDeduct:boolean;ingredients:Ingredient[]}
  | {type:'checkout';lines:{variantId:string;quantityMicros:number}[];addons?:{materialId:string;portions:number;expectedPriceMinor:number;expectedPortionMicros:number}[];expectedTotalMinor:number;date:string}
  | {type:'add_expense';name:string;amountMinor:number;date:string}
  | {type:'refund';invoiceId:string;date:string}

export type Reply =
  | {kind:'done'} | {kind:'saved';data:string}
  | {kind:'inventory';data:Material[]} | {kind:'catalog';data:Product[]}
  | {kind:'addons';data:Addon[]} | {kind:'waste_records';data:WasteRecord[]}
  | {kind:'product_details';data:ProductDetail[]} | {kind:'purchases';data:Purchase[]}
  | {kind:'expenses';data:Expense[]} | {kind:'invoice';data:Invoice}
  | {kind:'sales_report';data:SalesReport} | {kind:'profit_report';data:ProfitReport}
export const businessRequest = (request: Action) => invoke<Reply>('business_action', {request})
export const businessErrors = new Map<unknown, MessageKey>([
  ['locked','locked'],['forbidden','forbidden'],['invalid_business_input','invalidBusinessInput'],
  ['business_record_missing','businessRecordMissing'],['insufficient_stock','insufficientStock'],
  ['price_changed','priceChanged'],['already_reversed','alreadyReversed'],['duplicate_business_name','duplicateBusinessName'],
])
// Parse decimal input without binary floating-point or exponent rounding.
export function scaled(s: string, decimals = 6): number {
  const raw = String(s).trim().replace(/[٠-٩]/g, d=>String(d.charCodeAt(0)-0x660)).replace(/[۰-۹]/g,d=>String(d.charCodeAt(0)-0x6f0)).replace('٫','.')
  if (!/^\d+(\.\d+)?$/.test(raw)) return NaN
  const [whole, part = ''] = raw.split('.')
  if (part.length > decimals) return NaN
  const n = BigInt(whole!) * (10n ** BigInt(decimals)) + BigInt(part.padEnd(decimals, '0') || '0')
  return n <= 9_000_000_000_000n ? Number(n) : NaN
}
export function amountFor(priceMinor: number, quantityMicros: number): number {
  if (!Number.isSafeInteger(priceMinor) || !Number.isSafeInteger(quantityMicros) || priceMinor < 0 || quantityMicros < 0) return NaN
  return Number((BigInt(priceMinor) * BigInt(quantityMicros) + 500000n) / 1000000n)
}
export function today() {
  const d = new Date()
  return d.getFullYear()+'-'+String(d.getMonth()+1).padStart(2,'0')+'-'+String(d.getDate()).padStart(2,'0')
}

// Normalize Arabic diacritics, common alef spelling and both Arabic digit sets.
export function searchKey(s: string): string {
  return String(s).toLocaleLowerCase().normalize('NFKD').replace(/\p{Mark}/gu,'').replace(/ـ/g,'').replace(/[أإآٱ]/g,'ا').replace(/ى/g,'ي').replace(/[٠-٩]/g,d=>String(d.charCodeAt(0)-0x660)).replace(/[۰-۹]/g,d=>String(d.charCodeAt(0)-0x6f0)).trim()
}
export function matchesSearch(query: string, ...fields: (string | number | null | undefined)[]): boolean {
  const all=searchKey(fields.filter(f=>f!=null).join(' '))
  return searchKey(query).split(/\s+/).every(token=>all.includes(token))
}
