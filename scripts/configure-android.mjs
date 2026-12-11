import assert from 'node:assert/strict'
import { URL } from 'node:url'
import { copyFile, mkdir, readFile, writeFile } from 'node:fs/promises'

const android = new URL('../src-tauri/gen/android/app/src/main/', import.meta.url)
const manifestPath = new URL('AndroidManifest.xml', android)
const manifest = await readFile(manifestPath, 'utf8')
const application = /<application(?=\s)[^>]*>/
assert.match(manifest, application, 'Unexpected Tauri Android manifest template')
const attributes = [
  'android:allowBackup="false"',
  'android:fullBackupContent="false"',
  'android:dataExtractionRules="@xml/mk_data_extraction_rules"',
]
const updated = manifest.replace(application, (tag) => {
  const cleaned = tag.replace(/\s+android:(?:allowBackup|fullBackupContent|dataExtractionRules)="[^"]*"/g, '')
  return cleaned.replace('<application', '<application\n        ' + attributes.join('\n        '))
})
await mkdir(new URL('res/xml/', android), { recursive: true })
await copyFile(
  new URL('../src-tauri/android/data_extraction_rules.xml', import.meta.url),
  new URL('res/xml/mk_data_extraction_rules.xml', android),
)
const mainActivity = /<activity(?=\s)[^>]*\bandroid:name="\.MainActivity"[^>]*>/
assert.match(updated, mainActivity, 'Unexpected Tauri MainActivity declaration')
const resized = updated.replace(mainActivity, (tag) => {
  const cleaned = tag.replace(/\s+android:windowSoftInputMode="[^"]*"/, '')
  return cleaned.replace('<activity', '<activity android:windowSoftInputMode="adjustResize"')
})
await copyFile(
  new URL('../src-tauri/android/MainActivity.kt', import.meta.url),
  new URL('java/com/mkcoffee/pos/MainActivity.kt', android),
)
await copyFile(
  new URL('../src-tauri/android/ReceiptPlugin.kt', import.meta.url),
  new URL('java/com/mkcoffee/pos/ReceiptPlugin.kt', android),
)
await writeFile(manifestPath, resized)
