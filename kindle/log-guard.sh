#!/bin/sh
# Optional Scribe 3 maintenance job, installed under /var/local/kindle-tablet-logs.
set -eu
umask 077
state=/var/local/kindle-tablet-logs
tmp=/var/tmp
exec 9>"$state/log-guard.lock"
flock -n 9 || exit 0

clean_uploads() {
    # upload_log may hand the path to another process before it opens the file.
    pidof upload_log >/dev/null && return 0
    find "$tmp" -maxdepth 1 -type f -user root -name 'showlog_upload_??????' -mmin +30 |
    while IFS= read -r file; do
        suffix=${file##*upload_}
        [ "${#suffix}" -eq 6 ] || continue
        case "$suffix" in
            *[!a-zA-Z0-9]*) continue ;;
        esac
        [ -f "$file" ] && [ ! -L "$file" ] || continue
        if ! fuser -s "$file" && ! pidof upload_log >/dev/null; then
            rm -f "$file"
        fi
    done
}

rotate() {
    file=$1
    [ -f "$file" ] && [ ! -L "$file" ] || return 0
    [ "$(stat -c %s "$file")" -gt 262144 ] || return 0
    # Keep the same inode for append-mode writers.
    tail -c 131072 "$file" > "$state/log-tail" && cat "$state/log-tail" > "$file"
    rm -f "$state/log-tail"
}

while :; do
    clean_uploads || :
    rotate "$tmp/kindle-tablet/app.log" || :
    rotate /var/local/kindle-tablet/usb.log || :
    sleep 600
done
