#!/bin/sh
set -eu
cd "$(dirname "$0")"
host=${1:-kindle}
app=/mnt/userstore/extensions/kindle-tablet
ssh "$host" "mkdir -p $app"
ssh "$host" "cat >$app/tablet-link.new && chmod 700 $app/tablet-link.new && mv $app/tablet-link.new $app/tablet-link" < link/target/armv7-unknown-linux-musleabihf/release/tablet-link
for file in hover.sh pad.lua usb.sh ink.lua start.sh; do
    ssh "$host" "cat >$app/$file.new && mv $app/$file.new $app/$file" < "$file"
done
ssh "$host" 'sh -s' <<'DEVICE'
set -eu
cd /mnt/userstore/extensions/kindle-tablet
chmod g+x .
chmod 755 start.sh
sh -n start.sh
sh -n hover.sh
sh -n usb.sh
LD_LIBRARY_PATH=/mnt/userstore/koreader/libs /mnt/userstore/koreader/luajit -e 'assert(loadfile("pad.lua"))'
db=/var/local/appreg.db
test -f appreg-before.db || sqlite3 "$db" ".backup appreg-before.db"
sqlite3 -bail "$db" <<'SQL'
BEGIN IMMEDIATE;
INSERT OR IGNORE INTO handlerIds VALUES('org.kindletablet.pad');
INSERT OR IGNORE INTO properties VALUES('org.kindletablet.pad','command','/bin/sh /mnt/userstore/extensions/kindle-tablet/start.sh');
INSERT OR IGNORE INTO properties VALUES('org.kindletablet.pad','extend-start','Y');
INSERT OR IGNORE INTO properties VALUES('org.kindletablet.pad','unloadPolicy','unloadOnPause');
INSERT OR IGNORE INTO properties VALUES('archive.displaytags.mimetypes','application/x-kindle-tablet','Kindle Tablet');
INSERT OR IGNORE INTO mimetypes VALUES('ktablet','MT:application/x-kindle-tablet');
INSERT OR IGNORE INTO extenstions VALUES('ktablet','MT:application/x-kindle-tablet');
INSERT OR IGNORE INTO associations VALUES('com.lab126.generic.extractor','extractor','GL:*.ktablet','true');
INSERT OR IGNORE INTO associations VALUES('org.kindletablet.pad','application','MT:application/x-kindle-tablet','true');
COMMIT;
SQL
book='/mnt/us/documents/Kindle Tablet.ktablet'
test -e "$book" || echo 'Kindle Tablet' > "$book"
DEVICE
