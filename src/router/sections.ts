import {
  Armchair, Boxes, CircleDollarSign, ClipboardList, Coffee,
  CreditCard, Package, Settings, ShoppingCart,
} from '@lucide/vue'

export const home = { path: '/', title: 'الرئيسية', icon: Coffee }

export const sections = [
  { path: '/pos', title: 'نقطة البيع', icon: ShoppingCart },
  { path: '/tables', title: 'الطاولات', icon: Armchair },
  { path: '/inventory', title: 'المخزون', icon: Boxes },
  { path: '/products', title: 'المنتجات', icon: Package },
  { path: '/purchases', title: 'المشتريات', icon: ClipboardList },
  { path: '/expenses', title: 'المصروفات', icon: CreditCard },
  { path: '/reports', title: 'التقارير', icon: CircleDollarSign },
  { path: '/settings', title: 'الإعدادات', icon: Settings },
] as const
