import { invoke } from '@tauri-apps/api/core'

export type BackupManifest = {
  formatVersion: number
  applicationVersion: string
  schemaVersion: number
  createdAt: string
  databaseBytes: number
  sha256: string
}

export type BackupHistory = { id: string; createdAt: string; sizeBytes: number }

type BackupRequest =
  | { type: 'create' | 'inspect' | 'history' | 'cancel' }
  | { type: 'restore'; token: string }

type BackupResponse =
  | { state: 'cancelled' }
  | { state: 'created'; manifest: BackupManifest }
  | { state: 'selected'; token: string; manifest: BackupManifest }
  | { state: 'restored' }
  | { state: 'history'; entries: BackupHistory[] }

export const backupAction = (request: BackupRequest) =>
  invoke<BackupResponse>('backup_action', { request })
