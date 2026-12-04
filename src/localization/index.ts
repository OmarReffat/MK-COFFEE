import { ref } from 'vue'

const ar = {
  home: 'الرئيسية', pos: 'نقطة البيع', tables: 'الطاولات', inventory: 'المخزون',
  products: 'المنتجات', purchases: 'المشتريات', expenses: 'المصروفات',
  reports: 'التقارير', settings: 'الإعدادات',
  skip: 'انتقل إلى المحتوى', navigation: 'التنقل الرئيسي', menu: 'قائمة التنقل',
  collapse: 'طي الشريط الجانبي', expand: 'توسيع الشريط الجانبي',
  chooseSection: 'اختر قسمًا من أقسام إدارة المقهى.',
  pending: 'هذا القسم لم يُنفّذ بعد.', returnHome: 'العودة إلى الرئيسية',
  dismiss: 'إغلاق',
  unexpectedError: 'حدث خطأ غير متوقع. حاول العودة إلى الصفحة الرئيسية أو أعد فتح التطبيق.',
  navigationError: 'تعذر فتح الصفحة. حاول مرة أخرى.',
} as const

export type MessageKey = keyof typeof ar

const en: Record<MessageKey, string> = {
  home: 'Home', pos: 'Point of sale', tables: 'Tables', inventory: 'Inventory',
  products: 'Products', purchases: 'Purchases', expenses: 'Expenses',
  reports: 'Reports', settings: 'Settings',
  skip: 'Skip to content', navigation: 'Primary navigation', menu: 'Navigation menu',
  collapse: 'Collapse sidebar', expand: 'Expand sidebar',
  chooseSection: 'Choose a section to manage your coffee shop.',
  pending: 'This section is pending implementation.', returnHome: 'Return home',
  dismiss: 'Dismiss',
  unexpectedError: 'An unexpected error occurred. Return home or restart the app.',
  navigationError: 'The page could not be opened. Try again.',
}

const locales = {
  ar: { direction: 'rtl', messages: ar },
  en: { direction: 'ltr', messages: en },
} as const

const locale = ref<keyof typeof locales>('ar')

export function setLocale(value: keyof typeof locales) {
  locale.value = value
}

export function syncDocumentLocale() {
  document.documentElement.lang = locale.value
  document.documentElement.dir = locales[locale.value].direction
}

export function t(key: MessageKey): string {
  return locales[locale.value].messages[key]
}
