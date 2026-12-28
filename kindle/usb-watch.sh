#!/bin/sh
# Read-only, time-bounded trace. Run on macOS, with Kindle reachable over SSH.
set -eu
umask 077
cd "$(dirname "$0")/.."
logs="dist/usb-diagnostics/$(date +%Y%m%d-%H%M%S)"
mkdir -p "$logs"
echo "$logs"
device() {
    ssh -T -S none -o ClearAllForwardings=yes -o BatchMode=yes -o ConnectTimeout=5 -o ServerAliveInterval=3 -o ServerAliveCountMax=2 kindle "$@"
}
device 'date; cat /proc/sys/kernel/random/boot_id /proc/uptime /proc/sys/kernel/tainted; ls /sys/class/android_usb; ls /sys/kernel/config/usb_gadget/mtpgadget/configs/c.1; status mtp; cat /sys/class/udc/*/state' > "$logs/baseline.log"
device 'timeout 600 dd if=/dev/kmsg bs=16384 2>/dev/null | awk "/mtu3|gadget|usb_f_|libcomposite|kobject|android_work|Oops|panic|BUG:|Call trace:|ttyGS|acm.pen/ {print;fflush()}"' >"$logs/kernel.log" 2>&1 &
kernel=$!
device 'timeout 600 tail -F /var/log/messages | awk "/mtp:|tizen-mtp|usbConfigured|usbUnconfigured|otg_role|usb_gadget/ {print;fflush()}"' >"$logs/mtp.log" 2>&1 &
mtp=$!
/usr/bin/log stream --style compact --predicate 'process == "kernel" AND (eventMessage CONTAINS[c] "0x1949" OR eventMessage CONTAINS[c] "Kindle Scribe@" OR eventMessage CONTAINS[c] "AppleUSBCDC")' >"$logs/mac.log" 2>&1 &
mac=$!
trap 'kill "$mac" "$mtp" "$kernel" 2>/dev/null || :' EXIT
device 'last=; for i in $(seq 1 1200); do state="power=$(cat /sys/class/power_supply/bd71827_ac/online) state=$(cat /sys/class/udc/*/state) udc=$(cat /sys/kernel/config/usb_gadget/mtpgadget/UDC) link=$(cat /tmp/kindle-tablet/status 2>/dev/null)"; if [ "$state" != "$last" ] || [ $((i%20)) = 0 ]; then echo "$(date +%T) $state"; last=$state;fi; usleep 500000; done' >"$logs/state.log" 2>&1
