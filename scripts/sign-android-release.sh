#!/usr/bin/env bash
# Use only the client's persistent, authorized Android signing key.
set -euo pipefail
: "${MK_ANDROID_KEYSTORE_BASE64:?Configure the protected release signing key}"
: "${MK_ANDROID_STORE_PASSWORD:?Configure the store password}"
: "${MK_ANDROID_KEY_ALIAS:?Configure the key alias}"
: "${MK_ANDROID_KEY_PASSWORD:?Configure the key password}"
: "${ANDROID_HOME:?Android SDK is required}"
input=${1:?Unsigned APK directory}
output=${2:?Output directory}
tools="$ANDROID_HOME/build-tools/37.0.0"
umask 077
key=$(mktemp)
aligned=$(mktemp --suffix=.apk)
trap 'rm -f "$key" "$aligned"' EXIT
printf '%s' "$MK_ANDROID_KEYSTORE_BASE64" | base64 --decode > "$key"
unset MK_ANDROID_KEYSTORE_BASE64
mkdir -p "$output"
count=0
while IFS= read -r -d '' apk; do
  name=$(basename "$apk")
  name=${name%-unsigned.apk}
  name=${name%.apk}
  target="$output/$name-signed.apk"
  test ! -e "$target"
  "$tools/zipalign" -f -P 16 4 "$apk" "$aligned"
  "$tools/apksigner" sign --ks "$key" --ks-key-alias "$MK_ANDROID_KEY_ALIAS" \
    --ks-pass env:MK_ANDROID_STORE_PASSWORD --key-pass env:MK_ANDROID_KEY_PASSWORD \
    --out "$target" "$aligned"
  "$tools/apksigner" verify --verbose "$target"
  "$tools/zipalign" -c -P 16 4 "$target"
  rm -f "$target.idsig"
  count=$((count+1))
done < <(find "$input" -type f -name '*.apk' -print0)
test "$count" -gt 0
(cd "$output" && sha256sum -- *.apk > SHA256SUMS)
