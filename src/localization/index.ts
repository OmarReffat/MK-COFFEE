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
  ownerSetup: 'إنشاء حساب المالك',
  login: 'تسجيل الدخول',
  lock: 'قفل التطبيق',
  logout: 'تسجيل الخروج',
  changePassword: 'تغيير كلمة المرور',
  displayName: 'الاسم المعروض',
  username: 'اسم المستخدم',
  password: 'كلمة المرور',
  currentPassword: 'كلمة المرور الحالية',
  confirmation: 'تأكيد كلمة المرور',
  showPassword: 'إظهار كلمات المرور',
  passwordGuidance: 'استخدم ١٢ حرفًا على الأقل.',
  usernameGuidance: 'استخدم ٣–٦٤ حرفًا لاتينيًا أو رقمًا أو نقطة أو شرطة.',
  working: 'جارٍ المعالجة…',
  retry: 'إعادة المحاولة',
  databaseUnavailable: 'تعذر فتح قاعدة البيانات. أعد المحاولة أو تحقق من ملفات التطبيق.',
  invalidProfile: 'تحقق من الاسم واسم المستخدم.',
  passwordPolicy: 'استخدم ١٢ حرفًا على الأقل دون تجاوز ٢٥٦ بايت.',
  passwordMismatch: 'كلمتا المرور غير متطابقتين.',
  invalidCredentials: 'بيانات الدخول غير صحيحة.',
  tryLater: 'محاولات كثيرة. انتظر قليلًا ثم أعد المحاولة.',
  setupClosed: 'تم إعداد التطبيق بالفعل.',
  locked: 'الجلسة مقفلة.',
  users: 'المستخدمون',
  security: 'إعدادات الأمان',
  newUser: 'مستخدم جديد',
  edit: 'تعديل',
  save: 'حفظ',
  active: 'نشط',
  disabled: 'موقوف',
  roles: 'الأدوار',
  owner: 'المالك',
  manager: 'المدير',
  cashier: 'أمين الصندوق',
  inventoryClerk: 'مسؤول المخزون',
  resetPassword: 'كلمة مرور جديدة للموظف',
  idleSeconds: 'القفل بعد ثوانٍ من عدم النشاط (٠ للتعطيل)',
  saved: 'تم الحفظ',
  forbidden: 'ليست لديك صلاحية لهذا الإجراء.',
  duplicateUsername: 'اسم المستخدم مستخدم بالفعل.',
  lastOwner: 'يجب أن يبقى مالك نشط واحد على الأقل.',
  unknownAccount: 'الحساب غير موجود.',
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
  ownerSetup: 'Create owner account',
  login: 'Sign in',
  lock: 'Lock application',
  logout: 'Sign out',
  changePassword: 'Change password',
  displayName: 'Display name',
  username: 'Username',
  password: 'Password',
  currentPassword: 'Current password',
  confirmation: 'Confirm password',
  showPassword: 'Show passwords',
  passwordGuidance: 'Use at least 12 characters.',
  usernameGuidance: 'Use 3–64 ASCII letters, digits, dots, or dashes.',
  working: 'Working…',
  retry: 'Retry',
  databaseUnavailable: 'The database could not be opened. Retry or check the application files.',
  invalidProfile: 'Check the name and username.',
  passwordPolicy: 'Use at least 12 characters and at most 256 bytes.',
  passwordMismatch: 'The passwords do not match.',
  invalidCredentials: 'The credentials are incorrect.',
  tryLater: 'Too many attempts. Wait a moment and try again.',
  setupClosed: 'This installation has already been set up.',
  locked: 'The session is locked.',
  users: 'Users',
  security: 'Security settings',
  newUser: 'New user',
  edit: 'Edit',
  save: 'Save',
  active: 'Active',
  disabled: 'Disabled',
  roles: 'Roles',
  owner: 'Owner',
  manager: 'Manager',
  cashier: 'Cashier',
  inventoryClerk: 'Inventory clerk',
  resetPassword: 'New employee password',
  idleSeconds: 'Lock after idle seconds (0 disables)',
  saved: 'Saved',
  forbidden: 'You lack permission for this action.',
  duplicateUsername: 'This username is already in use.',
  lastOwner: 'Keep at least one active owner.',
  unknownAccount: 'The account no longer exists.',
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
