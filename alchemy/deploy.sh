#!/bin/bash
# Puts alchemy/out/host online at https://arena.makscee.ru. Build it first: alchemy/build.sh play host
# The site is files and alchemy/serve.mjs, nothing else runs or is kept there.
set -euo pipefail
cd "$(dirname "$0")/.."
H=m1; D=arena-online; L=ru.makscee.arena-holding; URL=https://arena.makscee.ru
for f in index.html heroes.html assets; do [ -e alchemy/out/host/$f ] || { echo "no alchemy/out/host/$f, run alchemy/build.sh play host"; exit 1; }; done
P=$(mktemp); trap 'rm -f "$P"' EXIT
cat > "$P" <<X
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>$L</string>
  <key>ProgramArguments</key><array>
    <string>/opt/homebrew/bin/node</string><string>/Users/admin/$D/serve.mjs</string><string>/Users/admin/$D/site</string><string>8791</string><string>/arena</string>
  </array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
  <key>StandardOutPath</key><string>/Users/admin/$D/server.log</string>
  <key>StandardErrorPath</key><string>/Users/admin/$D/server.log</string>
</dict></plist>
X
ssh $H "mkdir -p $D/site/assets"
# New parts first, then the pages that name them, then the parts nobody names any more.
rsync -a alchemy/out/host/assets/ $H:$D/site/assets/
rsync -a alchemy/out/host/index.html alchemy/out/host/heroes.html $H:$D/site/
rsync -a --delete alchemy/out/host/ $H:$D/site/
rsync -a alchemy/serve.mjs $H:$D/serve.mjs
rsync -a "$P" $H:Library/LaunchAgents/$L.plist
ssh $H "chmod 644 Library/LaunchAgents/$L.plist; launchctl bootout gui/\$(id -u)/$L 2>/dev/null; for i in 1 2 3 4 5 6 7 8 9 10; do launchctl bootstrap gui/\$(id -u) ~/Library/LaunchAgents/$L.plist 2>/dev/null && break; sleep 1; done"
# What is online has to be what was built.
for f in index.html:/ heroes.html:/heroes $(cd alchemy/out/host && for a in assets/*; do echo "$a:/$a"; done); do
  here=$(shasum -a 256 < "alchemy/out/host/${f%%:*}"); there=
  for i in 1 2 3 4 5; do there=$(curl -fsS "$URL${f#*:}" 2>/dev/null | shasum -a 256); [ "$here" = "$there" ] && break; sleep 1; done
  [ "$here" = "$there" ] || { echo "$URL${f#*:} is not what was built"; exit 1; }
done
echo "online: $URL"
