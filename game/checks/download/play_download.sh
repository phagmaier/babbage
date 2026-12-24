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
    export XDG_DATA_HOME="$PWD/player"
    game=(xvfb-run -a -s "-screen 0 1920x1080x24" ./Babbage.x86_64)
    ;;
  MINGW* | MSYS*)
    "$(cygpath "$SYSTEMROOT")/System32/tar.exe" -xf "$(cygpath -w "$archive")"
    checks=$(cygpath -m "$checks")
    APPDATA=$(cygpath -w "$PWD/player")
    export APPDATA
    game=(./Babbage.exe)
    ;;
esac

cd Babbage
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
