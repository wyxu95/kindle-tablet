#!/bin/sh
# Use only the original Kindle MTP gadget and its single android0 instance.
set -eu
umask 077
run=/tmp/kindle-tablet
exec 7>"$run/usb.lock"
flock -n 7 || exit 0
cd /sys/kernel/config/usb_gadget/mtpgadget
flag=/var/local/system/no_transitions
guard=$run/serial-session
power=/sys/class/power_supply/bd71827_ac/online
supported() {
    [ "$(uname -r)" = 6.6.77-lab126 ] &&
    [ "$(ls ..)" = mtpgadget ] &&
    [ "$(ls /sys/class/android_usb)" = android0 ] &&
    [ "$(kdb get system/driver/filesystem/NO_TRANSITIONS)" = "$flag" ] &&
    [ -L configs/c.1/ffs.mtp ]
}
supported || { echo "$(date) unsupported USB configuration"; exit 1; }
[ -p "$run/events" ] || exit 0
# Leave an active file transfer alone. A later unplug lets us prepare safely.
while [ -n "$(cat UDC)" ] && [ ! -L configs/c.1/acm.pen ]; do
    [ -p "$run/events" ] || exit 0
    sleep 1
done
if [ -e "$flag" ] || [ -L "$flag" ]; then
    [ "$(readlink "$flag")" = "$guard" ] || exit 1
fi
echo "$(date) prepare $(cat /proc/sys/kernel/random/boot_id)"
if [ -z "$(cat UDC)" ]; then
    [ -d functions/acm.pen ] || mkdir functions/acm.pen
    [ -L configs/c.1/acm.pen ] || ln -s functions/acm.pen configs/c.1/
fi
[ -L configs/c.1/acm.pen ] && [ -c /dev/ttyGS0 ]
: >"$guard"
[ -L "$flag" ] || ln -s "$guard" "$flag"
# Stay alive across application exits while the USB cable remains connected.
# The stock service probes MTP and then detaches it when transitions are suppressed.
attempted=0
while :; do
    if [ "$(cat "$power")" = 0 ]; then
        attempted=0
        if [ ! -p "$run/events" ]; then
            if [ "$(readlink "$flag")" = "$guard" ]; then unlink "$flag"; fi
            unlink "$guard"
            if [ -z "$(cat UDC)" ]; then
                if [ -L configs/c.1/acm.pen ]; then unlink configs/c.1/acm.pen; fi
                if [ -d functions/acm.pen ]; then rmdir functions/acm.pen || :; fi
            fi
            echo "$(date) unplugged with pad closed"
            exit 0
        fi
    elif [ -p "$run/events" ] && [ "$attempted" = 0 ] && [ -z "$(cat UDC)" ] && [ -f /tmp/ignore_usb_sysfs ]; then
        sleep 1
        if supported && [ "$(cat "$power")" = 1 ] && [ -p "$run/events" ] &&
           [ "$(readlink "$flag")" = "$guard" ] && [ -z "$(cat UDC)" ] &&
           [ "$(cat /sys/class/udc/*/state)" = "not attached" ] &&
           ! lsmod | grep -qE '^(g_mass_storage|usb_f_mass_storage|g_ether) '; then
            attempted=1
            echo "$(date) serial enumeration"
            /usr/bin/mtp.sh udc enable || echo "$(date) failed to enable"
        fi
    fi
    sleep 1
done
