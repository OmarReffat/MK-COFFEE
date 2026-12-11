import { invoke } from '@tauri-apps/api/core'

export type ProductType = 'regular' | 'stock' | 'weight'
export type StockConfig = { productType: ProductType; opening: number; minimum: number; measureLabel: string }
export type Balance = {
  itemId?: string; linked?: boolean
  productId: string; name: string; productType: ProductType; available: number
  onHand: number; reserved: number; minimum: number; measureLabel: string
}
export type MovementKind = 'opening' | 'addition' | 'adjustment' | 'sale' | 'cancel_reversal' | 'delete_reversal'
export type Movement = { id: string; kind: MovementKind; quantity: number; previous: number; resulting: number; reason: string; actor: string | null; recordedAt: string }
type StockAction = { type: 'read' }
  | { type: 'movements'; productId: string }
  | { type: 'adjust'; productId: string; operationId: string; quantity: number; setBalance: boolean; reason: string }

export const stockAction = <T>(request: StockAction) => invoke<T>('stock_action', { request })
