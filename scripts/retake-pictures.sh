#!/bin/sh
# Retakes the app's test pictures on the Mac, Linux and Windows at once, for the commit this worktree is on,
# and brings the changed pictures and control lists back into this worktree (nothing is committed).
#   sh scripts/retake-pictures.sh [CARGO_TEST_ARGS...]   (default: --no-fail-fast, every app test)
# Each machine's run holds its slot.py slot. Linux runs cargo in the Flatpak SDK, Windows in a .ps1 (Master
# Control's mc-exec); each builds in a throwaway worktree and removes it. Run from the worktree root, with the changes
# committed: the workers are sent the commit over the local network (scripts/send-commit.sh), not local changes.
set -u
args=${*:---no-fail-fast}
branch=$(git rev-parse --abbrev-ref HEAD)
head=$(git rev-parse HEAD)
# check-worker.sh sends the commit as this ref and deletes it after the run.
ref="refs/checks/run/$head-$$"
slot=~/.agents/library/owner-preferences/scripts/slot.py
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
topic=$(printf %s "$branch" | tr -c 'A-Za-z0-9-' '-' | cut -c1-40)

cat > "$tmp/linux.sh" <<EOF
set -e
cd ~/Projects/herbs-download-manager
W=~/Projects/wt-hdm-linux-pictures-$topic
[ -d "\$W" ] && git worktree remove --force "\$W"
git worktree add -q --detach "\$W" $head
cd "\$W" && git log --oneline -1
flatpak run --filesystem=home --share=network --command=sh org.gnome.Sdk//51 -c "export PATH=/usr/lib/sdk/rust-stable/bin:\\\$PATH CARGO_TARGET_DIR=\\\$HOME/.cache/hdm-check-target; UPDATE_SNAPSHOTS=1 cargo test -p hdm-app $args 2>&1 | awk '/panicked/ { print; getline; print; next } /test result|FAILED|^error|exit successfully/'" || true
git status --short app/tests/snapshots | awk '{print \$2}' | grep -v '\.old\.png$\|\.new\.' > ~/pictures-$topic.txt || true
tar czf ~/pictures-$topic.tgz -T ~/pictures-$topic.txt
cd ~/Projects/herbs-download-manager && git worktree remove --force "\$W"
EOF

cat > "$tmp/windows.ps1" <<EOF
\$repo = Join-Path \$env:USERPROFILE 'Projects\herbs-download-manager'
\$w = Join-Path \$env:USERPROFILE 'Projects\wt-hdm-windows-pictures-$topic'
Set-Location \$repo
if (Test-Path \$w) { git worktree remove --force \$w }
git worktree add -q --detach \$w $head
Set-Location \$w
git log --oneline -1
\$env:UPDATE_SNAPSHOTS = '1'
# Four build jobs: a full app run with the default ran out of paging file (os error 1455) and left corrupt rlibs, and
# no picture came back (D1, 2026-12-12).
\$env:CARGO_BUILD_JOBS = '4'
cmd /c "cargo test -p hdm-app $args 2>&1" | Select-String -Pattern 'test result|panicked|FAILED|^error|exit successfully' -Context 0,1
\$files = git status --short app/tests/snapshots | ForEach-Object { \$_.Substring(3) } | Where-Object { \$_ -notmatch '\.old\.png\$|\.new\.' }
# tar reads the names from a file: 512 changed pictures passed as arguments overran Windows' 32 KB command line, and
# no picture came back (G1, 2026-12-11).
if (\$files) {
    \$list = Join-Path \$env:USERPROFILE 'pictures-$topic.txt'
    \$files | Set-Content -Encoding ascii \$list
    tar czf (Join-Path \$env:USERPROFILE 'pictures-$topic.tgz') -T \$list
    if (\$LASTEXITCODE -ne 0) { "error: tar exited \$LASTEXITCODE packing \$(\$files.Count) pictures" }
}
Set-Location \$repo
# A fresh worktree gets skill junctions: remove each with rmdir, never recursively through one.
foreach (\$d in (Get-ChildItem -Directory "\$w\.agents\skills","\$w\.claude\skills" -ErrorAction SilentlyContinue)) { cmd /c rmdir "\$(\$d.FullName)" }
foreach (\$d in "\$w\.agents\skills","\$w\.claude\skills","\$w\.agents","\$w\.claude") { if (Test-Path \$d) { cmd /c rmdir "\$d" } }
git worktree remove --force \$w
EOF

home=$(mc-exec windows 'echo %USERPROFILE%' | tail -1 | tr -d '\r')
lhome=$(mc-exec linux 'echo "$HOME"' | tail -1)
mc-exec linux --put "$tmp/linux.sh" "$lhome/pictures-$topic.sh" >/dev/null
mc-exec windows --put "$tmp/windows.ps1" "$home\\pictures-$topic.ps1" >/dev/null
python3 "$slot" run linux --who "pictures $branch (Linux)" -- sh scripts/check-worker.sh linux "bash ~/pictures-$topic.sh" \
    "git -C ~/Projects/herbs-download-manager update-ref -d $ref" --send "$head" "$ref" > "$tmp/linux.log" 2>&1 &
python3 "$slot" run windows --who "pictures $branch (Windows)" -- sh scripts/check-worker.sh windows "powershell -ExecutionPolicy Bypass -File $home\\pictures-$topic.ps1" \
    "git -C \"%USERPROFILE%\\Projects\\herbs-download-manager\" update-ref -d $ref" --send "$head" "$ref" --windows > "$tmp/windows.log" 2>&1 &
python3 "$slot" run mac --who "pictures $branch (Mac)" -- sh -c "UPDATE_SNAPSHOTS=1 cargo test -p hdm-app $args 2>&1 | grep -E 'test result|panicked|FAILED|^error|exit successfully'" > "$tmp/mac.log" 2>&1
wait
status=0
for m in mac linux windows; do
    echo "== $m"
    grep -E 'test result|panicked|FAILED|^error|exit successfully|^send-commit:|^[0-9a-f]{8} ' "$tmp/$m.log" | grep -v 'ok\. 0 passed'
    grep -qE 'FAILED|^error' "$tmp/$m.log" && status=1
    # A run that never got to its tests (a failed build, a lost machine) says so, rather than bringing back nothing quietly.
    grep -q 'test result' "$tmp/$m.log" || { echo "error: $m ran no tests"; status=1; }
done
mc-exec linux --get "$lhome/pictures-$topic.tgz" "$tmp/linux.tgz" >/dev/null 2>&1 && tar xzf "$tmp/linux.tgz"
mc-exec windows --get "$home\\pictures-$topic.tgz" "$tmp/windows.tgz" >/dev/null 2>&1 && tar xzf "$tmp/windows.tgz"
mc-exec linux "rm -f ~/pictures-$topic.sh ~/pictures-$topic.tgz ~/pictures-$topic.txt" >/dev/null
mc-exec windows "del $home\\pictures-$topic.ps1 $home\\pictures-$topic.tgz $home\\pictures-$topic.txt" >/dev/null 2>&1
echo "== changed pictures and lists:"
git status --short app/tests/snapshots | grep -v '\.old\.png' | wc -l
exit $status
