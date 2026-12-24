#!/usr/bin/env bash
set -euo pipefail

archive=$(realpath "$1")
checks=$(realpath "$(dirname "$0")/..")
cd "$(mktemp -d)"
mkdir player
saves="$PWD/player/Babbage"
case "$(uname -s)" in
  Linux)
    tar -xzf "$archive"
    notices_for_system=()
    export XDG_DATA_HOME="$PWD/player"
    game=(xvfb-run -a -s "-screen 0 1920x1080x24" ./Babbage.x86_64)
    ;;
  MINGW* | MSYS*)
    "$(cygpath "$SYSTEMROOT")/System32/tar.exe" -xf "$(cygpath -w "$archive")"
    checks=$(cygpath -m "$checks")
    APPDATA=$(cygpath -w "$PWD/player")
    export APPDATA
    game=(./Babbage.exe)
    notices_for_system=("mingw-w64.txt:MinGW-w64 runtime")
    ;;
esac

cd Babbage
notices=(
  "../LICENSE.txt:MIT License"
  "README.txt:godot-rust.txt"
  "godot.txt:Juan Linietsky"
  "godot-parts.txt:FreeType"
  "godot-rust.txt:https://github.com/godot-rust/gdext/tree/v"
  "godot-rust.txt:Mozilla Public License Version 2.0"
  "rust-libraries.txt:https://crates.io/crates/godot-core/"
  "rust-libraries.txt:https://crates.io/crates/toml/"
  "rust-standard-library.txt:The Rust Project Developers"
  "gcc.txt:GCC RUNTIME LIBRARY EXCEPTION"
  "${notices_for_system[@]}"
)
for notice in "${notices[@]}"; do
  if ! grep -qF "${notice#*:}" "licences/${notice%%:*}"; then
    echo "The download has no notice in licences/${notice%%:*} that says: ${notice#*:}"
    exit 1
  fi
done

printf '[autoload]\n\nStartCheck="*%s/download/start_check.gd"\n' "$checks" > override.cfg

visit() {
  timeout 90 "${game[@]}" --audio-driver Dummy -- "$1" 2>&1 | tee ../visit.log
  grep -q "^Download check passed: $1" ../visit.log
}

visit first_visit
visit second_visit
truncate -s -5 "$saves/progress.toml"
cp "$saves/progress.toml" ../damaged.toml
visit damaged_visit
cmp ../damaged.toml "$saves/progress.damaged-1.toml"
visit training_visit

old_save="$checks/download/save-before-first-release"
rm -r "$saves"
cp -r "$old_save" "$saves"
visit old_save_visit
cmp "$old_save/progress.toml" "$saves/progress.toml"
