import {
  Armchair, Boxes, CircleDollarSign, ClipboardList, Coffee,
  CreditCard, Package, Settings, ShoppingCart,
} from '@lucide/vue'

export const home = { path: '/', title: 'home', icon: Coffee } as const

export const sections = [
  { path: '/pos', title: 'pos', width: 'full', icon: ShoppingCart },
  { path: '/tables', title: 'tables', icon: Armchair },
  { path: '/inventory', title: 'inventory', width: 'full', icon: Boxes },
  { path: '/products', title: 'products', icon: Package },
  { path: '/purchases', title: 'purchases', icon: ClipboardList },
  { path: '/expenses', title: 'expenses', icon: CreditCard },
  { path: '/reports', title: 'reports', icon: CircleDollarSign },
  { path: '/settings', title: 'settings', icon: Settings },
] as const
