#!/bin/sh
set -eu
app=/mnt/userstore/extensions/kindle-tablet
if [ "$(id -u)" != 0 ]; then
    exec /var/local/kmc/bin/su -s /bin/sh -c "$app/start.sh"
fi
umask 077
mkdir -p /tmp/kindle-tablet
cd /tmp/kindle-tablet
exec 8>app.lock
flock -n 8 || { lipc-set-prop com.lab126.appmgrd stop app://org.kindletablet.pad; sleep 1; exit 0; }
: >app.log
exec >>app.log 2>&1
export DISPLAY=:0
# The handwriting keyboard registers once with the current WetInkHandler.
refresh_keyboard() {
    kb_pid=$(pidof kb) || return 0
    wi_pid=$(pidof WetInkHandler) || return 0
    kb_start=$(awk '{print $22}' "/proc/$kb_pid/stat") || return 0
    wi_start=$(awk '{print $22}' "/proc/$wi_pid/stat") || return 0
    if [ "$kb_start" -lt "$wi_start" ] && status wi | grep -q start/running &&
       status kb | grep -qx "kb start/running, process $kb_pid"; then
        echo "Reconnecting handwriting keyboard to WetInkHandler $wi_pid"
        restart kb || echo "Keyboard reconnect failed" >&2
    fi
}

# The shell managing the shelf request can be terminated by appmgrd.
# Keep the boot-local driver check and the canvas together in a child.
launch_pad() {
    mkdir -p /var/local/kindle-tablet
    guard=/var/local/kindle-tablet-logs/log-guard.sh
    if [ -x "$guard" ]; then
        nohup setsid "$guard" 8>&- </dev/null >/dev/null 2>&1 &
    fi
    rm -f events status clear
    if ! sh "$app/hover.sh" on; then
        echo "Hover unavailable, continuing with the current stylus driver" >&2
    fi
    # The existing notebook supervisor may replace WetInkHandler and the reader.
    owners=/var/lib/reader-pen-select/owners
    for i in $(seq 1 40); do
        wet=$(pidof WetInkHandler || :)
        if [ -n "$wet" ] && [ -c /dev/input/stylus ] && status wi | grep -q start/running; then
            [ -f "$owners" ] || break
            if read -r reader attached <"$owners" && [ "$attached" = "$wet" ] && [ -d "/proc/$reader" ]; then
                break
            fi
        fi
        sleep 1
    done
    refresh_keyboard
    mkfifo events clear
    nohup setsid sh "$app/usb.sh" 8>&- </dev/null >>/var/local/kindle-tablet/usb.log 2>&1 &
    "$app/tablet-link" 8>&- &
    link=$!
    cleanup() {
        kill "$link" 2>/dev/null || :
        rm -f events status clear
    }
    trap cleanup EXIT
    case "$(sha256sum /usr/lib/libKindleHWRCanvasShared.so)" in
        871464cfdd3eddd7e39f3c7d09855f93a2699968afed48f7c1288cc406107dca' '*) export KT_INK=1 ;;
    esac
    LD_LIBRARY_PATH=/usr/lib:/lib LD_PRELOAD=/usr/lib/libfreetype.so.6 /mnt/userstore/koreader/luajit "$app/pad.lua"
}

launch_pad </dev/null &
pad=$!
lipc-set-prop com.lab126.appmgrd stop app://org.kindletablet.pad || :
wait "$pad"
