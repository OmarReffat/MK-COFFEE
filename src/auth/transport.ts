import { invoke } from '@tauri-apps/api/core'
import type { InjectionKey } from 'vue'

export type User = { id: string; username: string; displayName: string }

export type Status =
  | { state: 'setup' | 'locked' }
  | { state: 'authenticated'; user: User; permissions: string[] }

export type Request =
  | { type: 'status' | 'activity' | 'lock' | 'logout' }
  | { type: 'setup'; name: string; username: string; password: string; confirmation: string }
  | { type: 'login'; username: string; password: string }
  | { type: 'change_password'; current: string; password: string; confirmation: string }

type Transport = (request: Request) => Promise<Status>

export const authTransport: InjectionKey<Transport> = Symbol('auth')
export const nativeAuth: Transport = (request) => invoke('auth_action', { request })

export type ManagedUser = User & { active: boolean; roles: string[] }
export type Administration = { users: ManagedUser[]; roles: string[]; inactivitySeconds: number }
export type UserEdit = {
  id: string | null
  username: string
  displayName: string
  active: boolean
  roles: string[]
  password: string | null
}

export const readAdministration = () => invoke<Administration>('admin_action', { request: { type: 'read' } })
export const saveUser = (edit: UserEdit) => invoke<void>('admin_action', { request: { type: 'save_user', ...edit } })
export const setInactivity = (seconds: number) => invoke<void>('admin_action', { request: { type: 'configure_inactivity', seconds } })
