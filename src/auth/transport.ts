import { invoke } from '@tauri-apps/api/core'
import type { InjectionKey } from 'vue'

export type User = { id: string; username: string; displayName: string }

export type Status =
  | { state: 'setup' | 'locked' }
  | { state: 'authenticated'; user: User }

export type Request =
  | { type: 'status' | 'activity' | 'lock' | 'logout' }
  | { type: 'setup'; name: string; username: string; password: string; confirmation: string }
  | { type: 'login'; username: string; password: string }
  | { type: 'change_password'; current: string; password: string; confirmation: string }

type Transport = (request: Request) => Promise<Status>

export const authTransport: InjectionKey<Transport> = Symbol('auth')
export const nativeAuth: Transport = (request) => invoke('auth_action', { request })
