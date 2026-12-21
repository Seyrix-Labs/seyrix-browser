#!/usr/bin/env bash
# Build a Seyrix Android APK without Gradle.
# Usage: build.sh [app-dir] [apk-name]
set -euo pipefail

SDK="${ANDROID_HOME:-/c/Users/lukan/android-sdk}"
BT="$SDK/build-tools/35.0.0"
ANDROID_JAR="$SDK/platforms/android-35/android.jar"
JDK_BIN="${JDK_BIN:-/c/Program Files/Microsoft/jdk-17.0.21.102-hotspot/bin}"
HERE="$(cd "$(dirname "$0")" && pwd)"
APP_DIR="${1:-$HERE}"
OUT_NAME="${2:-SeyrixBrowser.apk}"
APP_DIR="$(cd "$APP_DIR" && pwd)"
OUT="$APP_DIR/build"
MANIFEST="$APP_DIR/AndroidManifest.xml"
RES_DIR="$APP_DIR/res"
JAVA_DIR="$APP_DIR/java"
KS="${SEYRIX_KEYSTORE:-$HOME/.seyrix-android-key.jks}"
KS_PASS="${SEYRIX_KEYSTORE_PASS:-seyrixandroid}"

if [ ! -f "$ANDROID_JAR" ]; then
  echo "Android platform not found: $ANDROID_JAR" >&2
  exit 1
fi

rm -rf "$OUT"
mkdir -p "$OUT/res" "$OUT/gen" "$OUT/classes" "$OUT/dex"

echo "==> Compile resources"
"$BT/aapt2.exe" compile --dir "$RES_DIR" -o "$OUT/res"

echo "==> Link resources"
"$BT/aapt2.exe" link \
  -o "$OUT/base.apk" \
  -I "$ANDROID_JAR" \
  --manifest "$MANIFEST" \
  --java "$OUT/gen" \
  --min-sdk-version 26 \
  --target-sdk-version 35 \
  --auto-add-overlay \
  -R "$OUT"/res/*.flat

echo "==> Compile Java"
"$JDK_BIN/javac" -source 11 -target 11 -nowarn \
  -cp "$ANDROID_JAR" \
  -d "$OUT/classes" \
  $(find "$JAVA_DIR" "$OUT/gen" -name '*.java')

echo "==> Dex"
"$JDK_BIN/java" -cp "$BT/lib/d8.jar" com.android.tools.r8.D8 \
  --min-api 26 \
  --lib "$ANDROID_JAR" \
  --output "$OUT/dex" \
  $(find "$OUT/classes" -name '*.class')

echo "==> Package dex"
python "$HERE/scripts/add-dex.py" "$OUT/base.apk" "$OUT/dex/classes.dex"

echo "==> Align"
"$BT/zipalign.exe" -f 4 "$OUT/base.apk" "$OUT/aligned.apk"

if [ ! -f "$KS" ]; then
  echo "==> Create signing key: $KS"
  "$JDK_BIN/keytool" -genkeypair \
    -keystore "$KS" \
    -alias seyrix \
    -keyalg RSA -keysize 2048 -validity 10000 \
    -storepass "$KS_PASS" -keypass "$KS_PASS" \
    -dname "CN=Seyrix, O=Seyrix Labs, C=NL"
fi

echo "==> Sign"
"$JDK_BIN/java" -jar "$BT/lib/apksigner.jar" sign \
  --ks "$KS" --ks-key-alias seyrix \
  --ks-pass "pass:$KS_PASS" --key-pass "pass:$KS_PASS" \
  --min-sdk-version 26 \
  --out "$OUT/$OUT_NAME" \
  "$OUT/aligned.apk"

echo "==> Verify"
"$JDK_BIN/java" -jar "$BT/lib/apksigner.jar" verify "$OUT/$OUT_NAME"
"$BT/aapt2.exe" dump badging "$OUT/$OUT_NAME" | head -5

echo
echo "APK: $OUT/$OUT_NAME"
