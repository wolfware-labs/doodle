#!/usr/bin/env bash
# Checks artic-root.jq on small samples of `cargo metadata` output.
set -euo pipefail
cd "$(dirname "$0")"
# Git Bash would rewrite the sample paths, and jq ends lines with CRLF on Windows.
export MSYS_NO_PATHCONV=1

git=git+https://github.com/wolfware-labs/artic.git
a=$(printf 'a%.0s' {1..40})
b=$(printf 'b%.0s' {1..40})

# package <source> <manifest path>
package() {
  jq -n --arg source "$1" --arg path "$2" '{source: $source, manifest_path: $path}'
}

root() {
  jq -s '{packages: ([{source: null, manifest_path: "/doodle/Cargo.toml"}] + .)}' |
    jq --raw-output --exit-status --from-file artic-root.jq 2>&1 | tr -d '\r'
}

accepts() {
  local name=$1 expected=$2 actual
  actual=$(root) || { echo "$name: refused: $actual"; exit 1; }
  [[ "$actual" == "$expected" ]] || { echo "$name: got $actual"; exit 1; }
}

# refuses <name> [<message>]
refuses() {
  local name=$1 actual
  local message=${2:-Artic at one full revision must be the only Git source}
  if actual=$(root); then echo "$name: accepted: $actual"; exit 1; fi
  [[ "$actual" == *"$message"* ]] || { echo "$name: $actual"; exit 1; }
}

{ package "$git?rev=$a#$a" /git/a/crates/artic-core/Cargo.toml
  package "$git?rev=$a#$a" /git/a/crates/artic-text/Cargo.toml; } | accepts "one revision" /git/a
package "$git?rev=$a#$a" 'C:\git\a\crates\artic-core\Cargo.toml' | accepts "Windows path" C:/git/a
{ package "$git?rev=$a#$a" /git/a/crates/artic-core/Cargo.toml
  package "$git?rev=$a#$a" /git/a/tools/x/Cargo.toml; } | accepts "crates beside another folder" /git/a
printf '' | refuses "no Artic package"
{ package "$git?rev=$a#$a" /git/a/crates/artic-core/Cargo.toml
  package "$git?rev=$b#$b" /git/b/crates/artic-text/Cargo.toml; } | refuses "two revisions"
{ package "$git?rev=$a#$a" /git/a/crates/artic-core/Cargo.toml
  package "${git%.git}?rev=$b#$b" /git/b/crates/artic-text/Cargo.toml; } | refuses "two spellings"
{ package "$git?rev=$a#$a" /git/a/crates/artic-core/Cargo.toml
  package "$git#$b" /git/b/crates/artic-text/Cargo.toml; } | refuses "pinned beside no revision"
package "$git?branch=main#$a" /git/a/crates/artic-core/Cargo.toml | refuses "branch"
package "$git#$a" /git/a/crates/artic-core/Cargo.toml | refuses "no revision"
package "$git?rev=${a:0:7}#$a" /git/a/crates/artic-core/Cargo.toml | refuses "short revision"
package "git+https://github.com/someone/artic.git?rev=$a#$a" /git/a/crates/artic-core/Cargo.toml |
  refuses "another repository"
package "$git?rev=$a#$a" /git/a/tools/x/Cargo.toml |
  refuses "no crates folder" "Artic's crates must be in one crates folder"
echo "artic-root.jq: 12 cases passed"
