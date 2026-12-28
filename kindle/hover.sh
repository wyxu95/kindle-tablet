#!/bin/sh
# Kindle Scribe 3, 5.20.1.0.2. Run as root on the Kindle with the pad closed.
set -eu
umask 077
stock=/lib/modules/6.6.77-lab126/device_module/drivers/input/touchscreen/wacom_i2c.ko
original=721cc52e5f89ca3766e363bc67e28486551edccffe8e7891533a7a3faf921b04
hover=fcf17a464dcb09e32478cd7f9bd85769ece2465d1f53e31c479a83a0009952a4
[ "$(uname -r)" = 6.6.77-lab126 ]
[ "$(sha256sum "$stock" | cut -d' ' -f1)" = "$original" ]
dir=/var/local/kindle-tablet
mkdir -p "$dir"
cd "$dir"
exec 9>hover.lock
flock -n 9
# inputN changes when the digitizer is rebound, even if event2 is reused.
instance() {
    [ "$(cat /sys/module/wacom_i2c/initstate)" = live ] || return 1
    [ -c /dev/input/stylus ] || return 1
    node=$(basename "$(readlink -f /dev/input/stylus)")
    [ "$(cat "/sys/class/input/$node/device/name")" = WacomDigitizer ] || return 1
    device=$(readlink -f "/sys/class/input/$node/device") || return 1
    boot=$(cat /proc/sys/kernel/random/boot_id) || return 1
    printf '%s %s %s\n' "$boot" "$device" "$hover"
}
if [ "${1:-}" = on ] && current=$(instance) && [ "$(cat hover.active 2>/dev/null)" = "$current" ]; then
    echo "Hover already active: $current"
    exit 0
fi
case "${1:-}" in
    prepare|on)
        # In wacom_i2c_irq, keep reporting XY when proximity is unchanged
        # and both tip and buttons are idle. .text + 0x1af0, ARM64 b.eq -> nop.
        cp "$stock" hover.new
        printf '\037\040\003\325' | dd of=hover.new bs=1 seek=7008 conv=notrunc 2>/dev/null
        [ "$(sha256sum hover.new | cut -d' ' -f1)" = "$hover" ]
        mv hover.new hover.ko
        [ "$1" != prepare ] || exit 0
        target=$dir/hover.ko ;;
    off) target=$stock ;;
    *) echo "Usage: sh hover.sh prepare|on|off" >&2; exit 2 ;;
esac
[ ! -p /tmp/kindle-tablet/events ] || { echo "Close Kindle Tablet first" >&2; exit 1; }
[ "$(cat /sys/module/wacom_i2c/refcnt)" = 0 ]
# A pen tap on the shelf can keep the stylus in proximity briefly.
tries=0
until [ "$(cat /sys/bus/i2c/devices/1-0009/pen_detect)" = 0 ] &&
      [ "$(lipc-get-prop com.lab126.wetinkhandler stylusInUse)" = 0 ]; do
    [ "$tries" -lt 25 ] || { echo "Stylus busy" >&2; exit 1; }
    tries=$((tries+1))
    usleep 200000
done
status wi | grep -q start/running
ready() {
    udevadm settle --timeout=5 || :
    [ -c /dev/input/stylus ] && getevent -lp /dev/input/stylus | grep -q WacomDigitizer
}
restore() {
    trap - EXIT
    if [ ! -d /sys/module/wacom_i2c ]; then
        insmod "$stock" || echo "Stock reload failed" >&2
    fi
    ready || echo "Digitizer unavailable" >&2
    status wi | grep -q start/running || start wi
}
trap restore EXIT
stop wi
rmmod wacom_i2c
rm -f hover.active
insmod "$target"
if ! ready; then
    rmmod wacom_i2c
    exit 1
fi
if [ "$1" = on ]; then
    instance >hover.active.new
    mv hover.active.new hover.active
fi
start wi
trap - EXIT
printf 'Loaded %s on %s\n' "$target" "$(readlink /dev/input/stylus)"
