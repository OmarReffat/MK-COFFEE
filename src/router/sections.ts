import {
  Armchair, Boxes, CircleDollarSign, ClipboardList, Coffee,
  CreditCard, FileText, Package, Settings, ShoppingCart,
} from '@lucide/vue'

export const home = { path: '/', title: 'home', icon: Coffee } as const

export const sections = [
  { path: '/pos', title: 'pos', permission: 'pos.sell', width: 'full', icon: ShoppingCart },
  { path: '/orders', title: 'openOrders', permission: 'pos.sell', icon: ClipboardList },
  { path: '/invoices', title: 'invoiceHistory', permission: 'invoices.read', width: 'full', icon: FileText },
  { path: '/tables', title: 'tables', permission: 'tables.manage', width: 'full', icon: Armchair },
  { path: '/inventory', title: 'inventory', permission: 'inventory.read', width: 'full', icon: Boxes },
  { path: '/beans', title: 'beans', permission: 'products.read', width: 'full', icon: Coffee },
  { path: '/products', title: 'products', permission: 'products.read', icon: Package },
  { path: '/purchases', title: 'purchases', permission: 'purchases.read', icon: ClipboardList },
  { path: '/expenses', title: 'expenses', permission: 'expenses.read', icon: CreditCard },
  { path: '/monthly', title: 'monthlyAccounts', permission: '', icon: FileText },
  { path: '/reports', title: 'reports', permission: 'reports.sales.read', icon: CircleDollarSign },
  { path: '/settings', title: 'settings', permission: 'settings.manage', icon: Settings },
] as const
