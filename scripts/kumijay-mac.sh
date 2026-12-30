#!/bin/sh
# Builds Kumi from the checkout this file is in, on a Mac: puts the panel's two devices in Live's User Library and sets up
# kumijay, the command that starts the panel. For the first install and for every update; it can be run again at any time.
#
#   sh scripts/kumijay-mac.sh
#
# Besides this checkout's target folder it changes ~/.kumi, the devices in the User Library, and ~/.zshrc, where it adds
# one line if there is no kumijay yet.
set -eu
PATH="$HOME/.cargo/bin:$PATH"; export PATH
say() { printf '\n== %s\n' "$*"; }
stop() { printf '%s\n' "$@" >&2; exit 1; }

here=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
cd -- "$here"
[ -f Cargo.lock ] && [ -f crates/kumi/Cargo.toml ] ||
  stop "This script has to stay in the scripts folder of Kumi's own code: $here isn't that."

# Nothing is changed before all of these are right.
if pgrep -x kumi >/dev/null 2>&1; then
  stop "Kumi is running. Stop it (Ctrl+C in its Terminal window), then run this again."
fi
xcode-select -p >/dev/null 2>&1 ||
  stop "Apple's command line tools are missing. Run  xcode-select --install  and wait until it's done, then run this again."
command -v cargo >/dev/null 2>&1 ||
  stop "Rust is missing (there is no cargo). Install it from https://rustup.rs, then run this again."
free=$(df -Pk . | awk 'NR == 2 { print $4 }')
[ "$free" -ge 8000000 ] || stop "Less than 8 GB is free on this disk. Free some space, then run this again."

commit=$(git rev-parse --short=8 HEAD 2>/dev/null) || commit=
kumi=$here/target/release/kumi
# What is in target/release to be started: a failed build can have replaced some of it.
programs() { for file in target/release/*; do if [ -f "$file" ] && [ -x "$file" ]; then cksum "$file"; fi; done; }
before=$(programs)

say "building Kumi${commit:+ $commit}"
echo "A first build took 5 min 41 s on an M3 Mac, and 36 to 51 min on an M1 MacBook Air short on memory."
echo "Compiler warnings on the way are normal. Wait until it says ready."
if ! { cargo build --release --workspace --locked --target-dir "$here/target" && "$kumi" --version; }; then
  say "The build failed. The lines above say why."
  if ! "$kumi" --version >/dev/null 2>&1; then
    stop "There is no Kumi here that starts."
  elif [ "$(programs)" = "$before" ]; then
    stop "The Kumi you had is still in place, and it starts."
  fi
  stop "Some of its programs are new already and others aren't, so Kumi may not work well until this has been run without a failure."
fi

say "putting the panel's devices in Live's User Library"
devices=$("$kumi" panel device --install) || {
  [ -z "$devices" ] || printf '%s\n' "$devices"
  say "Kumi is built, but its devices for Live couldn't all be put in place. The lines above say why."
  exit 1
}
printf '%s\n' "$devices"

say "setting up the kumijay command"
# This Kumi as it is typed in Terminal. In quotes if its folder has more than plain letters in its name.
case "$kumi" in
  *[!A-Za-z0-9/._-]*) typed="'$(printf '%s' "$kumi" | sed "s/'/'\\\\''/g")' --panel" ;;
  *) typed="$kumi --panel" ;;
esac
line="alias kumijay=\"$(printf '%s' "$typed" | sed 's/[\\"$`]/\\&/g')\""
rc=$HOME/.zshrc
# Every line that makes a kumijay, as an alias or a function; comments don't. -a, and C: whatever else is in the file.
name='(^|[;&|{[:space:]])'
there=$(LC_ALL=C grep -av '^[[:space:]]*#' "$rc" 2>/dev/null |
  LC_ALL=C grep -aE "${name}alias[[:space:]]([^#]*[[:space:]])?kumijay=|${name}(function[[:space:]]+kumijay|kumijay[[:space:]]*\(\))" || true)
# What a line starts, without its quotes and with the home folder written out, so that other ways to write it are the same.
plain() { printf '%s\n' "$1" | LC_ALL=C sed -e '$!d' -e 's/^.*kumijay=//' -e "s/[\"'\\\\]//g" -e 's/[[:space:]]*$//'; }
start="$typed"
if [ -n "$there" ]; then
  has=$(plain "$there")
  case "$has" in
    "~/"*) has=$HOME${has#"~"} ;;
    "\$HOME/"*) has=$HOME${has#"\$HOME"} ;;
    "\${HOME}/"*) has=$HOME${has#"\${HOME}"} ;;
  esac
  if [ "$(plain "kumijay=$has")" = "$(plain "$line")" ]; then
    start=kumijay
    echo "kumijay is there already, and starts this Kumi."
  else
    echo "There is another kumijay in ~/.zshrc, and it was left as it is:"
    printf '%s\n' "$there" | sed 's/^/  /'
    echo "To start this Kumi with kumijay, put this line there instead:"
    printf '  %s\n' "$line"
  fi
else
  # A last line without an end would run on into the new one.
  end=; if [ -s "$rc" ] && [ -n "$(tail -c 1 "$rc")" ]; then end='
'; fi
  if printf '%s%s\n' "$end" "$line" 2>/dev/null >> "$rc"; then
    start=kumijay
    echo "This line was added to ~/.zshrc:"
  else
    echo "~/.zshrc couldn't be written. To have the kumijay command, add this line to it:"
  fi
  printf '  %s\n' "$line"
fi
case "${SHELL:-zsh}" in
  *zsh) ;;
  *) start=$typed; echo "Your Terminal uses $SHELL, which doesn't read ~/.zshrc: put the line in its own startup file for kumijay to work." ;;
esac

say "ready: Kumi${commit:+ build $commit} is installed"
[ -z "$commit" ] || echo "Old and new builds can have the same version number, so go by $commit."
echo
# Kumi sees and changes a Set through its bridge in Live. It finds the bridge by this file (find_bridge_config), in the
# User Library the devices went to. kumi doctor says it too, but with the bridge there it also connects to an open Live.
library=$(printf '%s\n' "$devices" | sed -n 's|^Kumi .* in your User Library: \(.*\)/Kumi/Audio Effects\..*$|\1|p')
scripts=${KUMI_REMOTE_SCRIPTS_DIR:-${library:+$library/Remote Scripts}}
reference=$scripts/AbletonMcpBridge/bridge-reference.json
if [ -z "$scripts" ]; then
  bridge=unknown
elif [ ! -e "$reference" ]; then
  bridge=missing
else
  config=$(LC_ALL=C sed -n 's/.*"config"[[:space:]]*:[[:space:]]*"\([^"\\]*\)".*/\1/p' "$reference" 2>/dev/null) || config=
  if [ -z "$config" ]; then bridge=unknown; elif [ -f "$config" ]; then bridge=there; else bridge=missing; fi
fi
if [ "$bridge" != there ]; then
  if [ "$bridge" = missing ]; then
    echo "First, only once: connect Kumi to Live. Its bridge isn't in Live yet, and without it Kumi can't see or change your Set."
  else
    echo "First, only once, if Kumi isn't connected to Live yet (this script couldn't tell):"
  fi
  # From a checkout Kumi packs its bridge with scripts/build-native-release.py. Apple's own python3 is too old for that.
  python3 -c 'import tomllib' >/dev/null 2>&1 ||
    echo "   This needs Python 3.11 or newer, which isn't here: install it from https://www.python.org/downloads first."
  echo "   Open a new Terminal window and paste:"
  # Without its look for a newer Kumi: that is a git fetch, and a question of git's for a name would freeze Kumi's screen.
  printf '     KUMI_NO_UPDATE_CHECK=1 %s\n' "${typed% --panel}"
  echo "   Kumi takes you through it. It signs you in, puts its bridge in Live (it asks before it restarts Live), and waits"
  echo "   while you set a Control Surface to AbletonMcpBridge in Live, in Settings > Link, Tempo & MIDI."
  echo "   Once Kumi is connected to Live, type /quit. Then go on here."
  echo
fi
echo "1. Start Kumi. Open a new Terminal window and type:"
printf '     %s\n' "$start"
echo "   Keep that window open. Ctrl+C in it stops Kumi."
echo "2. Open Live 12 and your Set."
# Kumi compares each device with the one in the User Library, byte for byte, and says which it had already.
case "$devices" in
  *"already had Kumi Panel and Kumi Panel Strip in your"*)
    echo "3. Kumi's devices are the same as before. The ones on your tracks can stay: no need to drag them in again." ;;
  *"already had Kumi Panel there"*)
    echo "3. Kumi Panel is the same as before. If it's on a track it can stay: no need to drag it in again."
    echo "   Kumi Panel Strip has changed. If it's on a track, delete it from the track and drag it in again." ;;
  *"already had Kumi Panel Strip there"*)
    echo "3. Kumi Panel has changed. If it's on a track, delete it from the track and drag it in again."
    echo "   Kumi Panel Strip is the same as before. If it's on a track it can stay." ;;
  *"Kumi put Kumi Panel and Kumi Panel Strip in your"*)
    echo "3. Kumi's devices are new, or have changed. If one is on a track, delete it from the track and drag it in again." ;;
  *"couldn't find Live's User Library"*)
    echo "3. Put Kumi's devices in your User Library, as Kumi says above." ;;
  *)
    echo "3. If one of Kumi's devices is on a track, delete it from the track and drag it in again." ;;
esac
echo "4. If no Kumi Panel is on a track yet: in Live's Browser, open User Library > Kumi > Audio Effects,"
echo "   drag Kumi Panel onto a track and click Open Kumi."
echo "   Kumi Panel Strip, beside it, is the small one: it shows Kumi on the device itself. Use one at a time."
echo "5. Choose the model in the panel, at the top right."
