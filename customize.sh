#!/system/bin/sh

ui_print "- Installing Chiribana API v1"

set_perm_recursive "$MODPATH" 0 0 0755 0644
set_perm "$MODPATH/bin/chiribana-api" 0 0 0755
