set -eu
export HOME="$RUNNER_TEMP/shelf-test"
mkdir -p "$HOME/.config/VRCShelfPortable" "$HOME/Library/Example/Assets" "$HOME/Library/Example/ProjectSettings" "$HOME/Library/Example/Packages"
echo 'm_EditorVersion: 2022.3.22f1' > "$HOME/Library/Example/ProjectSettings/ProjectVersion.txt"
printf %s "$HOME/Library" > "$HOME/.config/VRCShelfPortable/root.txt"
vrc-shelf --index
grep -q Example "$HOME"/.config/VRCShelfPortable/libraries/*/index.json
vrc-shelf &
pid=$!
trap 'kill "$pid" || true' EXIT
timeout 35 xdotool search --sync --onlyvisible --name 'VRC Shelf'
sleep 5
kill -0 "$pid"
import -window root "$RUNNER_TEMP/window.png"
tesseract "$RUNNER_TEMP/window.png" stdout 2>/dev/null | tee "$RUNNER_TEMP/text"
grep -i Example "$RUNNER_TEMP/text"
