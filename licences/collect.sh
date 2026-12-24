#!/usr/bin/env bash
set -euo pipefail

destination=$1
mkdir -p "$destination"

heading() {
  printf '\n%s\n%s\n\n' "================================================================" "$1"
}

licence_in() {
  local folder=$1 name
  for name in LICENSE-MIT LICENSE-MIT.md LICENSE LICENSE.txt; do
    if [[ -s "$folder/$name" ]]; then
      echo "$folder/$name"
      return
    fi
  done
  echo "No MIT licence was found in $folder. Add its notice to licences/collect.sh." >&2
  return 1
}

cargo tree --offline --locked -p babbage-bridge --target "$rustTarget" \
  -e normal,no-proc-macro --prefix none --no-dedupe -f '{p}|{l}' \
  | grep -v '^babbage-' | sort -u > libraries
test -s libraries

echo "The Rust libraries inside Babbage, and the licence each is used under." > "$destination/rust-libraries.txt"
while IFS='|' read -r library licence; do
  name=${library%% v*}
  version=${library#* v}
  version=${version%% *}
  {
    heading "$name $version ($licence)"
    echo "Source code: https://crates.io/crates/$name/$version"
    case "$licence" in
      MPL-2.0)
        echo "The full licence is in godot-rust.txt."
        ;;
      *MIT*)
        echo
        text=$(licence_in "$crateSources/$name-$version")
        cat "$text"
        ;;
      *)
        echo "$name has the licence $licence, which licences/collect.sh doesn't handle yet." >&2
        exit 1
        ;;
    esac
  } >> "$destination/rust-libraries.txt"
done < libraries

godot_rust=$(sed -n 's/^godot v\([^|]*\)|MPL-2.0$/\1/p' libraries)
test -n "$godot_rust"
{
  echo "Babbage contains godot-rust $godot_rust, unchanged, under the Mozilla Public License 2.0."
  echo "Its source code is at https://github.com/godot-rust/gdext/tree/v$godot_rust"
  echo "and, for each of its libraries, at the crates.io address in rust-libraries.txt."
  heading "Mozilla Public License 2.0"
  cat "$licenceTexts/MPL-2.0.txt"
} > "$destination/godot-rust.txt"

{
  echo "Rust's standard library, by the Rust Project contributors, is used under the MIT licence."
  echo "These are the notices of everything in its source code. Not all of it is in Babbage."
  find "$rustLibrarySource/" -mindepth 1 -type f \
    \( -name 'LICENSE-MIT*' -o -name LICENSE -o -name LICENSE.txt \) | sort | while read -r text; do
    heading "$(dirname "${text#"$rustLibrarySource/"}")"
    cat "$text"
  done
} > "$destination/rust-standard-library.txt"

cp "$godotSource/LICENSE.txt" "$destination/godot.txt"
cp "$godotSource/COPYRIGHT.txt" "$destination/godot-parts.txt"
{
  echo "Babbage contains small parts of the runtime library of GCC, the GNU Compiler Collection."
  echo "This exception to GCC's own licence allows them in programs under any licence."
  heading "GCC Runtime Library Exception 3.1"
  cat "$licenceTexts/GCC-exception-3.1.txt"
} > "$destination/gcc.txt"

{
  echo "Babbage is free, and its code is under the MIT licence in LICENSE.txt, beside the game."
  echo "It also contains the work of many others:"
  echo
  echo "godot.txt                  Godot Engine $godotVersion, which runs the game"
  echo "godot-parts.txt            the libraries and fonts inside Godot"
  echo "godot-rust.txt             godot-rust $godot_rust, and where to get its source code"
  echo "rust-libraries.txt         every Rust library in the game, and its source code"
  echo "rust-standard-library.txt  Rust's standard library"
  echo "gcc.txt                    parts of GCC"
} > "$destination/README.txt"

if [[ -n "${mingwSource:-}" ]]; then
  tar -xOf "$mingwSource" --wildcards '*/COPYING.MinGW-w64-runtime.txt' > "$destination/mingw-w64.txt"
  echo "mingw-w64.txt              parts of MinGW-w64, which connect Rust to Windows" >> "$destination/README.txt"
fi

{
  echo
  echo "Babbage learned from first names published by the US Social Security Administration,"
  echo "which are in the public domain under CC0."
} >> "$destination/README.txt"
chmod -R u+w "$destination"
for text in "$destination"/*; do
  test -s "$text"
done
