#!/system/bin/sh

# Substituted by the packager. Never infer the ABI from the ZIP filename.
package_abi='@ABI@'
device_abi=$(getprop ro.product.cpu.abi 2>/dev/null) || device_abi=
case "${ARCH:-}" in
  arm64|arm64-v8a) manager_abi=arm64-v8a ;;
  x64|x86_64) manager_abi=x86_64 ;;
  '') manager_abi= ;;
  *) abort "! Unsupported manager architecture: $ARCH" ;;
esac
device_abi=${device_abi:-$manager_abi}
case "$device_abi" in
  arm64-v8a|x86_64) ;;
  *) abort "! Unknown or unsupported device ABI: $device_abi" ;;
esac
if [ "$device_abi" != "$package_abi" ] ||
   { [ -n "$manager_abi" ] && [ "$manager_abi" != "$package_abi" ]; }; then
  abort "! Wrong package ($package_abi) for device $device_abi / $manager_abi"
fi

chiribana_version_code() {
  [ "$(sed -n 's/^id=//p' "$1/module.prop")" = chiribana_api ] || return 1
  [ "$(cat "$1/APIVERSION")" = 1 ] || return 1
  code=$(sed -n 's/^versionCode=//p' "$1/module.prop") || return 1
  case "$code" in
    ''|0*|*[!0-9]*) return 1 ;;
  esac
  [ "${#code}" -le 10 ] && [ "$code" -le 2147483647 ] || return 1
  printf '%s' "$code"
}

new_code=$(chiribana_version_code "$MODPATH") || abort "! Invalid package metadata or API version"
active=/data/adb/modules/chiribana_api
if [ -f "$active/module.prop" ]; then
  old_code=$(chiribana_version_code "$active") || abort "! Incompatible installed module or API version"
  [ "$new_code" -ge "$old_code" ] || abort "! Refusing a module downgrade"
fi

ui_print "- Installing Chiribana API ($package_abi)"

set_perm_recursive "$MODPATH" 0 0 0755 0644
set_perm "$MODPATH/bin/chiribana-api" 0 0 0755
