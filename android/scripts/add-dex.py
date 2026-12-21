"""Add classes.dex to an APK built by aapt2 (no zip tool needed)."""
import sys
import zipfile

apk_path, dex_path = sys.argv[1], sys.argv[2]

with open(dex_path, "rb") as f:
    data = f.read()

with zipfile.ZipFile(apk_path, "a", zipfile.ZIP_DEFLATED) as apk:
    name = "classes.dex"
    names = apk.namelist()
    if name in names:
        raise SystemExit("classes.dex already in APK")
    apk.writestr(name, data)

print("Added classes.dex (%d bytes)" % len(data))
