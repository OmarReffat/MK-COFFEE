#!/usr/bin/env bash
set -euo pipefail
adb push portability/portability_fixture /data/local/tmp/mk-portability
adb shell chmod 700 /data/local/tmp/mk-portability
adb push portability/windows.mkb /data/local/tmp/mk-windows.mkb
adb shell /data/local/tmp/mk-portability verify windows /data/local/tmp/mk-windows-restored /data/local/tmp/mk-windows.mkb
adb shell /data/local/tmp/mk-portability create android /data/local/tmp/mk-android-source /data/local/tmp/mk-android.mkb
adb pull /data/local/tmp/mk-android.mkb portability/android.mkb
