#!/usr/bin/env bash
# Build the Windows installer with Inno Setup (ISCC.exe).
# Usage: packaging/windows/build-installer.sh
# Output: target/release/installer/SeyrixBrowserSetup.exe
set -euo pipefail
cd "$(dirname "$0")/../.."

EXE="target/release/seyrix-browser.exe"
DLL="target/release/WebView2Loader.dll"
[ -f "$EXE" ] || { echo "Missing $EXE. Run: cargo build --release"; exit 1; }
[ -f "$DLL" ] || { echo "Missing $DLL. Run: cargo build --release"; exit 1; }

ISCC=""
for candidate in \
    "$LOCALAPPDATA/Programs/Inno Setup 6/ISCC.exe" \
    "/c/Program Files (x86)/Inno Setup 6/ISCC.exe" \
    "/c/Program Files/Inno Setup 6/ISCC.exe" \
    "$(command -v iscc || true)"; do
    if [ -n "$candidate" ] && [ -f "$candidate" ]; then
        ISCC="$candidate"
        break
    fi
done
[ -n "$ISCC" ] || { echo "Inno Setup 6 (ISCC.exe) not found."; exit 1; }

"$ISCC" packaging/windows/seyrix-browser.iss
OUT="target/release/installer/SeyrixBrowserSetup.exe"
[ -f "$OUT" ] || { echo "Installer was not created: $OUT"; exit 1; }
echo "Built $OUT"
