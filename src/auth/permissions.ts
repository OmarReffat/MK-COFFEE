import type { InjectionKey } from 'vue'

export const canAccess: InjectionKey<(permission?: string) => boolean> = Symbol('canAccess')
