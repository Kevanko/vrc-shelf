set -eu
export HOME="$RUNNER_TEMP/shelf-test"
mkdir -p "$HOME/.config/VRCShelfPortable" "$HOME/Library/Example/Assets" "$HOME/Library/Example/ProjectSettings" "$HOME/Library/Example/Packages"
echo 'm_EditorVersion: 2022.3.22f1' > "$HOME/Library/Example/ProjectSettings/ProjectVersion.txt"
printf %s "$HOME/Library" > "$HOME/.config/VRCShelfPortable/root.txt"
vrc-shelf --index
grep -q Example "$HOME"/.config/VRCShelfPortable/libraries/*/index.json
export WEBKIT_DISABLE_COMPOSITING_MODE=1
vrc-shelf --check-view > "$RUNNER_TEMP/view" 2>&1 &
pid=$!
trap 'kill "$pid" || true' EXIT
timeout 35 xdotool search --sync --onlyvisible --name 'VRC Shelf'
for i in {1..20}; do
  kill -0 "$pid"
  if grep -q 'check:project Example' "$RUNNER_TEMP/view"; then break; fi
  sleep 1
done
cat "$RUNNER_TEMP/view"
grep -q 'check:project Example' "$RUNNER_TEMP/view"
