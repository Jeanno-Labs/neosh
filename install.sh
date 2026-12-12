#!/bin/sh
# Puts neosh on your PATH, with what it works with: navi (one file, no Node;
# NSH-140), starship, fzf, carapace and bash-completion. It checks the system
# first and says what it found and how it will install what is missing
# (NSH-128): with Homebrew when there is one, else into ~/.local/bin without
# sudo (NSH-130). Piped from curl, neosh is the latest release's, its sha256
# checked; with no release for the machine, or with --source, it is built
# from source, which needs Rust (https://rustup.rs) and git.
#
#   curl -fsSL https://raw.githubusercontent.com/jeanno-labs/neosh/main/install.sh | sh
#   ./install.sh               from a checkout: builds the code you have
#   ./install.sh --check       only says what it found and would do
#   ./install.sh --update      only neosh and navi, newer or not, in a line
#                              each; `neosh --update` runs this
#   ./install.sh --deps fzf    only those (navi node starship fzf carapace
#                              bash-completion font); `neosh --setup` runs this
#
# Run it again to update; --uninstall removes neosh. At the end it asks
# whether neosh should be your login shell (no unless yes;
# NEOSH_LOGIN_SHELL=yes|no answers without asking); yes adds it to
# /etc/shells by sudo and runs chsh. NEOSH_INSTALL_NAVI=no leaves navi out,
# NEOSH_INSTALL_EXTRAS=no all but neosh and navi.
#
# Programs go in ~/.local/bin (NEOSH_BIN_DIR), Node in
# ~/.local/share/neosh-node. Built from source when piped from curl, the
# checkout is cloned to ~/.local/share/neosh (NEOSH_SRC). Releases are looked
# for at NEOSH_RELEASE_URL, navi's installer at NEOSH_NAVI_INSTALLER.
set -eu

repo_url=${NEOSH_REPO:-https://github.com/jeanno-labs/neosh.git}
release_url=${NEOSH_RELEASE_URL:-https://github.com/jeanno-labs/neosh/releases/latest/download}
self_url=https://raw.githubusercontent.com/jeanno-labs/neosh/main/install.sh
navi_url=${NEOSH_NAVI_INSTALLER:-https://raw.githubusercontent.com/Jeanno-Labs/navi/main/navi/install.sh}
src_dir=${NEOSH_SRC:-"$HOME/.local/share/neosh"}
bin_dir=${NEOSH_BIN_DIR:-"$HOME/.local/bin"}
node_dir="$HOME/.local/share/neosh-node"
os_release=${NEOSH_OS_RELEASE:-/etc/os-release}
target="$bin_dir/neosh"
clone_marker="$src_dir/.git/neosh-install"
usage_words='neosh is a bash-compatible shell with navi inside'
# NSH-133: the newest glibc the Linux releases need (built on Ubuntu 22.04).
release_glibc=2.35

say() { printf '%s\n' "$*"; }
fail() { printf 'install.sh: %s\n' "$*" >&2; exit 1; }
# Only a neosh is replaced or removed: found by the words of its usage, without running it.
ours() { [ -f "$target" ] && grep -qaF "$usage_words" "$target"; }
has() { command -v "$1" >/dev/null 2>&1; }
# One line for each thing done, dim on a terminal.
step() {
  if [ -t 1 ] && [ -z "${NO_COLOR:-}" ]; then printf '\033[2m· %s\033[0m\n' "$*"; else printf '· %s\n' "$*"; fi
}
# A path, with ~ for the home folder.
show() {
  # shellcheck disable=SC2088
  case $1 in "$HOME"/*) printf '~/%s' "${1#"$HOME"/}" ;; *) printf '%s' "$1" ;; esac
}

source_only='' mode=install deps=''
case "${1:-}" in
  --uninstall)
    if ours; then
      rm "$target"
      say "Removed $target"
    elif [ -e "$target" ]; then
      fail "$target is not neosh; leaving it alone"
    else
      say "neosh is not installed in $bin_dir"
    fi
    say "Your history (~/.neosh_history) and ~/.neoshrc are kept."
    exit 0 ;;
  --source) source_only=1; shift ;;
  --check) mode=check; shift ;;
  --update) mode=update; shift ;;
  --deps) mode=deps; shift; deps="$*"; shift $# ;;
esac
[ $# -eq 0 ] || fail "unknown option: $1 (try --source, --check, --update, --deps or --uninstall)"

# --- What this system is (NSH-128) ---

os=$(uname -s) arch=$(uname -m)
on_path=
case ":$PATH:" in *":$bin_dir:"*) on_path=1 ;; esac
# What goes in the bin folder is found first, as neosh's setup puts it first.
PATH="$bin_dir:$PATH"
export PATH

# NSH-85: the first Homebrew on PATH that is this machine's own: on Apple
# silicon not an Intel one left in /usr/local, which asks for a password.
find_brew() {
  silicon=
  if [ "$os" = Darwin ] && { [ "$arch" = arm64 ] || [ "$(sysctl -n hw.optional.arm64 2>/dev/null || true)" = 1 ]; }; then silicon=1; fi
  old_ifs=$IFS
  IFS=:
  for d in $PATH; do
    IFS=$old_ifs
    [ -n "$d" ] && [ -x "$d/brew" ] || continue
    case "$silicon$d" in 1/usr/local/*) continue ;; esac
    printf '%s\n' "$d/brew"
    return 0
  done
  IFS=$old_ifs
  return 1
}
brew=$(find_brew) || brew=

distro=
if [ "$os" = Darwin ]; then
  distro="macOS $(sw_vers -productVersion 2>/dev/null || true)"
elif [ -r "$os_release" ]; then
  # shellcheck disable=SC1090
  distro=$(. "$os_release" && printf '%s' "${PRETTY_NAME:-${NAME:-}}") || distro=
fi
glibc=
if [ "$os" = Linux ]; then
  glibc=$(getconf GNU_LIBC_VERSION 2>/dev/null | awk '{ print $2 }') || glibc=
  [ -n "$glibc" ] || glibc=$(ldd --version 2>/dev/null | awk 'NR == 1 { print $NF }') || glibc=
fi

# Whether version $1 is at least $2, by major and minor.
ver_ge() {
  a=${1#v} b=$2
  a1=${a%%.*} b1=${b%%.*} a2=0 b2=0
  case $a in *.*) a2=${a#*.} a2=${a2%%.*} ;; esac
  case $b in *.*) b2=${b#*.} b2=${b2%%.*} ;; esac
  a1=$(printf '%s' "$a1" | tr -cd 0-9) a2=$(printf '%s' "$a2" | tr -cd 0-9)
  [ "${a1:-0}" -gt "$b1" ] || { [ "${a1:-0}" -eq "$b1" ] && [ "${a2:-0}" -ge "$b2" ]; }
}

bash_completion() {
  set --
  [ -z "$brew" ] || set -- "$(dirname "$(dirname "$brew")")/share/bash-completion/bash_completion"
  [ "$os" = Darwin ] || set -- "$@" /home/linuxbrew/.linuxbrew/share/bash-completion/bash_completion /usr/share/bash-completion/bash_completion
  for f; do [ -f "$f" ] && { show "$f"; return 0; }; done
  return 1
}

nerd_font() {
  if [ "$os" = Darwin ]; then set -- "$HOME/Library/Fonts" /Library/Fonts; else set -- "$HOME/.local/share/fonts" "$HOME/.fonts" /usr/share/fonts /usr/local/share/fonts; fi
  for d; do
    for f in "$d"/*[Nn]erd* "$d"/*/*[Nn]erd*; do [ -e "$f" ] && return 0; done
  done
  return 1
}

# Whether $1 is here and new enough; $ver says what was found.
have() {
  ver=
  case $1 in
    neosh) ours && ver=$("$target" --version 2>/dev/null | awk '{ print $2 }') ;;
    node) has node && { ver=$(node -p process.versions.node 2>/dev/null) || ver='?'; ver_ge "$ver" 22; } ;;
    fzf) has fzf && { ver=$(fzf --version 2>/dev/null | awk '{ print $1 }'); ver_ge "$ver" 0.48; } ;;
    git) has git && ver=$(git --version 2>/dev/null | awk '{ print $3 }') ;;
    starship) has starship && ver=$(starship --version 2>/dev/null | awk 'NR == 1 { print $2 }') ;;
    bash-completion) ver=$(bash_completion) ;;
    font) nerd_font && ver="a Nerd Font" ;;
    *) has "$1" && ver=$(show "$(command -v "$1")") ;;
  esac
}

# How a missing $1 gets installed, or the command to install it yourself.
hint() {
  case $1 in
    git) if [ "$os" = Darwin ]; then say "xcode-select --install"; elif has apt-get; then say "sudo apt install git"; else say "install git with your package manager"; fi ;;
    bash-completion) if has apt-get; then say "sudo apt install bash-completion"; else say "install bash-completion with your package manager"; fi ;;
    font) say "get one from https://www.nerdfonts.com" ;;
    *) if has apt-get; then say "sudo apt install $1"; else say "install $1 with your package manager"; fi ;;
  esac
}
# Whether this installer can install $1 here.
can() {
  case $1 in
    navi | node | starship | fzf | carapace) return 0 ;;
    bash-completion | font) [ -n "$brew" ] ;;
    *) return 1 ;;
  esac
}
method() {
  where="into $(show "$bin_dir")"
  if ! can "$1"; then say "not by this installer: $(hint "$1")"; return; fi
  if [ -n "$brew" ] && [ "$1" != navi ]; then say "Homebrew"; return; fi
  case $1 in
    node) say "nodejs.org's Node 22, into $(show "$node_dir")" ;;
    navi) say "navi's installer, $where" ;;
    starship) say "starship's installer, $where" ;;
    *) say "its GitHub release, $where" ;;
  esac
}

# NSH-64: the release asset for this machine, named by Rust's target triple.
release_target() {
  r_arch=$arch
  # An arm Mac running this shell under Rosetta still gets the arm build.
  if [ "$os" = Darwin ] && [ "$(sysctl -n hw.optional.arm64 2>/dev/null || true)" = 1 ]; then r_arch=arm64; fi
  case "$os/$r_arch" in
    Darwin/arm64 | Darwin/aarch64) echo aarch64-apple-darwin ;;
    Darwin/x86_64) echo x86_64-apple-darwin ;;
    Linux/x86_64 | Linux/amd64) echo x86_64-unknown-linux-gnu ;;
    Linux/aarch64 | Linux/arm64) echo aarch64-unknown-linux-gnu ;;
    *) return 1 ;;
  esac
}
# NSH-133: a Linux release needs glibc $release_glibc or newer.
glibc_ok() { [ "$os" != Linux ] || { [ -n "$glibc" ] && ver_ge "$glibc" "$release_glibc"; }; }

here=$(cd "$(dirname "$0")" 2>/dev/null && pwd) || here=
[ -n "$here" ] && [ -f "$here/Cargo.toml" ] && [ -f "$here/src/main.rs" ] || here=
how_neosh() {
  if [ -n "$here" ]; then say "built from this checkout"
  elif [ -z "$source_only" ] && triple=$(release_target) && glibc_ok; then say "the latest release for $triple"
  else say "built from source (needs Rust and git)"
  fi
}

# What this run sees to: neosh (unless --deps), navi and the extras; git, curl and tar are only looked at.
want=
if [ "$mode" = deps ]; then
  for d in $deps; do
    case $d in
      navi | node | starship | fzf | carapace | bash-completion | font) ;;
      *) fail "--deps: $d is not one of navi node starship fzf carapace bash-completion font" ;;
    esac
    want="$want $d"
  done
elif [ "$mode" = update ]; then
  want=
  [ "${NEOSH_INSTALL_NAVI:-yes}" = no ] || want=navi
else
  want=navi
  [ "${NEOSH_INSTALL_EXTRAS:-yes}" = no ] || want="$want starship fzf carapace bash-completion"
fi

# NSH-128: what was found, and how what is missing will be installed.
check() {
  row() { printf '  %-16s %s\n' "$1" "$2"; }
  say "neosh's installer: checking this system first."
  row system "$os $arch${distro:+, $distro}${glibc:+, glibc $glibc}"
  if [ -n "$brew" ]; then row Homebrew "$(show "$brew")"; else row Homebrew "none: programs go in $(show "$bin_dir"), without sudo"; fi
  if [ "$os" = Linux ]; then
    if has apt-get; then row apt "there (only said, never run: it needs sudo)"; else row apt none; fi
  fi
  sudo_for=
  for t in $want; do
    { have "$t" || can "$t"; } || sudo_for="$sudo_for $t"
  done
  if [ -n "$sudo_for" ] && [ "$os" = Linux ]; then row sudo "never run; you would need it for:$sudo_for"; else row sudo "not needed"; fi
  if [ -n "${SSH_CONNECTION:-}" ]; then row "over SSH" "yes: fonts and colours are set in the terminal you connect from"; fi
  if [ "$mode" != deps ]; then
    if have neosh; then row neosh "$ver in $(show "$bin_dir") → $(how_neosh)"; else row neosh "missing → $(how_neosh)"; fi
  fi
  for t in $want git curl tar; do
    if have "$t"; then
      row "$t" "${ver:-there}"
    elif [ "$t" = navi ] && [ "${NEOSH_INSTALL_NAVI:-yes}" = no ]; then
      row navi "missing → left out (NEOSH_INSTALL_NAVI=no)"
    elif [ -n "$ver" ]; then
      case $t in node) min=22 ;; fzf) min=0.48 ;; *) min='?' ;; esac
      row "$t" "$ver, older than $min → $(method "$t")"
    else
      row "$t" "missing → $(method "$t")"
    fi
  done
  say ""
}

if [ "$mode" = check ]; then
  check
  exit 0
fi

# --- Installing what is missing (NSH-130) ---

got='' kept='' missed=''
note_missed() { missed="$missed
  $1"; }
tail_log() { grep -v '^[[:space:]]*$' "$1" | tail -n 6 | sed 's/^/    /'; }
scratch() { mkdir -p "$1" && mktemp -d "$1/.neosh-install.XXXXXX"; }

sha256() {
  if has shasum; then shasum -a 256 "$1" | awk '{ print $1 }'
  elif has sha256sum; then sha256sum "$1" | awk '{ print $1 }'
  else return 1
  fi
}
# Downloads $1 to $2, checked against the sha256 $3.
fetch() {
  curl -fsSL "$1" -o "$2" 2>/dev/null || { why="could not download $1"; return 1; }
  sum=$(sha256 "$2") || { why="there is no shasum or sha256sum to check it"; return 1; }
  [ "$sum" = "$3" ] || { why="$(basename "$2") does not match its sha256"; return 1; }
}

brew_get() {
  step "brew install $*"
  log=$(mktemp "${TMPDIR:-/tmp}/neosh-brew.XXXXXX")
  if NONINTERACTIVE=1 HOMEBREW_NO_ENV_HINTS=1 "$brew" install "$@" </dev/null >"$log" 2>&1; then
    rm -f "$log"
    return 0
  fi
  tail_log "$log"
  rm -f "$log"
  why="brew could not install it"
  return 1
}

get_node() {
  if [ -n "$brew" ]; then brew_get node; return; fi
  case "$os/$arch" in
    Linux/x86_64 | Linux/amd64) na=linux-x64 ;;
    Linux/aarch64 | Linux/arm64) na=linux-arm64 ;;
    Linux/armv7l) na=linux-armv7l ;;
    Darwin/arm64) na=darwin-arm64 ;;
    Darwin/x86_64) na=darwin-x64 ;;
    *) why="nodejs.org has no Node for $os $arch"; return 1 ;;
  esac
  dist=https://nodejs.org/dist/latest-v22.x
  sums=$(curl -fsSL "$dist/SHASUMS256.txt" 2>/dev/null) || { why="could not reach nodejs.org"; return 1; }
  name=$(printf '%s\n' "$sums" | awk -v s="-$na.tar.gz" '$2 ~ /^node-v/ && substr($2, length($2) - length(s) + 1) == s { print $2; exit }')
  hash=$(printf '%s\n' "$sums" | awk -v n="$name" '$2 == n { print $1; exit }')
  [ -n "$name" ] || { why="nodejs.org lists no Node 22 for $na"; return 1; }
  step "${name%.tar.gz} from nodejs.org, into $(show "$node_dir")"
  work=$(scratch "$(dirname "$node_dir")") || { why="could not write in $(dirname "$node_dir")"; return 1; }
  if ! fetch "$dist/$name" "$work/$name" "$hash" || ! tar -xzf "$work/$name" -C "$work" 2>/dev/null || [ ! -x "$work/${name%.tar.gz}/bin/node" ]; then
    rm -rf "$work"
    why=${why:-"could not unpack $name"}
    return 1
  fi
  rm -rf "$node_dir"
  mv "$work/${name%.tar.gz}" "$node_dir"
  rm -rf "$work"
  mkdir -p "$bin_dir"
  for p in node npm npx; do
    # Only a link of this installer's is replaced.
    if [ -e "$bin_dir/$p" ] || [ -L "$bin_dir/$p" ]; then
      case $(readlink "$bin_dir/$p" 2>/dev/null || true) in
        "$node_dir"/*) rm -f "$bin_dir/$p" ;;
        *) why="$(show "$bin_dir/$p") is there already and is not this installer's"; return 1 ;;
      esac
    fi
    ln -s "$node_dir/bin/$p" "$bin_dir/$p"
  done
}

# NSH-140: navi's installer downloads navi's single file, which needs no Node.
get_navi() {
  step "navi's installer, into $(show "$bin_dir")"
  work=$(scratch "${TMPDIR:-/tmp}") || return 1
  # Fetched whole first: piped, a failed download would run as an empty script and pass.
  if ! curl -fsSL "$navi_url" -o "$work/navi.sh" 2>/dev/null; then
    rm -rf "$work"
    why="could not download $navi_url"
    return 1
  fi
  # Its own lines (how to try navi) are not shown: neosh's come last.
  if ! NAVI_BIN_DIR="$bin_dir" sh "$work/navi.sh" </dev/null >"$work/log" 2>&1; then
    tail_log "$work/log"
    rm -rf "$work"
    why="navi's installer failed"
    return 1
  fi
  rm -rf "$work"
}

get_starship() {
  if [ -n "$brew" ]; then brew_get starship; return; fi
  step "starship's installer, into $(show "$bin_dir")"
  work=$(scratch "${TMPDIR:-/tmp}") || return 1
  mkdir -p "$bin_dir"
  if ! curl -fsSL https://starship.rs/install.sh -o "$work/starship.sh" 2>/dev/null; then
    rm -rf "$work"
    why="could not download https://starship.rs/install.sh"
    return 1
  fi
  if ! sh "$work/starship.sh" -y -b "$bin_dir" </dev/null >"$work/log" 2>&1; then
    tail_log "$work/log"
    rm -rf "$work"
    why="starship's installer failed"
    return 1
  fi
  rm -rf "$work"
}

# fzf and carapace: the latest GitHub release for this machine, its sha256
# checked against the release's checksums.
get_release() {
  if [ -n "$brew" ]; then brew_get "$1"; return; fi
  case $1 in fzf) repo=junegunn/fzf ;; *) repo=carapace-sh/carapace-bin ;; esac
  case $arch in
    x86_64 | amd64) ga=amd64 ;;
    aarch64 | arm64) ga=arm64 ;;
    armv7l | armv7) ga=armv7 ;;
    *) why="it has no release for $arch"; return 1 ;;
  esac
  go=$(printf '%s' "$os" | tr '[:upper:]' '[:lower:]')
  tag=$(curl -fsSL -o /dev/null -w '%{url_effective}' "https://github.com/$repo/releases/latest" 2>/dev/null) || tag=
  tag=${tag##*/}
  case $tag in v[0-9]*) v=${tag#v} ;; *) why="could not find its latest release"; return 1 ;; esac
  case $1 in
    fzf) asset="fzf-$v-${go}_$ga.tar.gz" sums="fzf_${v}_checksums.txt" ;;
    *) asset="carapace-bin_${v}_${go}_$ga.tar.gz" sums="carapace-bin_${v}_checksums.txt" ;;
  esac
  base="https://github.com/$repo/releases/download/$tag"
  hash=$(curl -fsSL "$base/$sums" 2>/dev/null | awk -v a="$asset" '$2 == a || $2 == "*" a { print $1; exit }') || hash=
  [ -n "$hash" ] || { why="$1 $v has no release for ${go}_$ga"; return 1; }
  step "$1 $v from github.com/$repo, into $(show "$bin_dir")"
  work=$(scratch "${TMPDIR:-/tmp}") || return 1
  if ! fetch "$base/$asset" "$work/$asset" "$hash" || ! tar -xzf "$work/$asset" -C "$work" 2>/dev/null || [ ! -f "$work/$1" ]; then
    rm -rf "$work"
    why=${why:-"could not unpack $asset"}
    return 1
  fi
  # Beside it, then moved, so a running one is not written over.
  if ! { mkdir -p "$bin_dir" && cp "$work/$1" "$bin_dir/.$1.new" && chmod 755 "$bin_dir/.$1.new" && mv -f "$bin_dir/.$1.new" "$bin_dir/$1"; }; then
    rm -rf "$work"
    why="could not write $(show "$bin_dir/$1")"
    return 1
  fi
  rm -rf "$work"
}

# $1, with the version found when there is one.
label() { case $ver in [0-9]*) printf '%s %s' "$1" "$ver" ;; *) printf '%s' "$1" ;; esac; }

# Installs $1 when it is missing, in one line, said in the summary; a
# failure says why and how to try again, and the rest goes on.
get() {
  if have "$1"; then
    kept="$kept, $(label "$1")"
    return 0
  fi
  why=
  if [ "$1" = navi ] && [ "${NEOSH_INSTALL_NAVI:-yes}" = no ]; then
    note_missed "navi: left out (NEOSH_INSTALL_NAVI=no); to install it: curl -fsSL $navi_url | sh"
    return 1
  fi
  if can "$1"; then
    case $1 in
      node) get_node ;;
      navi) get_navi ;;
      starship) get_starship ;;
      fzf | carapace) get_release "$1" ;;
      bash-completion) brew_get bash-completion@2 ;;
      font) brew_get --cask font-jetbrains-mono-nerd-font ;;
    esac && {
      # dash remembers where it found a program; what was just put first is found anew.
      hash -r 2>/dev/null || true
      have "$1"
    } && {
      got="$got, $(label "$1")"
      step "$(label "$1") is installed."
      return 0
    }
    why=${why:-"it is still not found after installing"}
    step "$1 was not installed: $why. To try again: curl -fsSL $self_url | sh -s -- --deps $1"
    note_missed "$1: $why; to try again: curl -fsSL $self_url | sh -s -- --deps $1"
  else
    step "$1 is not installed: $(hint "$1")"
    note_missed "$1: $(hint "$1")"
  fi
  return 1
}

# NSH-132: `neosh --setup` asks for what it needs; only that, said in lines.
if [ "$mode" = deps ]; then
  status=0
  for t in $want; do get "$t" || status=1; done
  exit "$status"
fi

[ "$mode" = update ] || check

if [ -e "$target" ] && ! ours; then
  fail "$target already exists and is not neosh. Remove it, or set NEOSH_BIN_DIR to install elsewhere."
fi

# Puts the program at $1 in place. Copied to a new name, then moved, so a
# running neosh is never written over.
put() {
  old=
  ours && old=$("$target" --version 2>/dev/null | awk '{ print $2 }')
  { mkdir -p "$bin_dir" && cp "$1" "$target.new" && chmod 755 "$target.new" && mv -f "$target.new" "$target"; } ||
    fail "could not put neosh in $bin_dir"
  if [ "$mode" = update ] && [ -n "$old" ]; then
    step "Updated neosh $old → $("$target" --version | awk '{ print $2 }')."
  else
    step "Installed $("$target" --version) to $(show "$target")"
  fi
  got="$got, neosh $("$target" --version | awk '{ print $2 }')"
}

# NSH-64: downloads the latest release's neosh for this machine, checks it
# against its .sha256 and installs it. Fails, saying why, when there is no
# release or no asset for this machine (NSH-133: or a glibc too old for
# it); a download that does not match its sha256 stops the installer.
prebuilt() {
  triple=$(release_target) || { step "There is no prebuilt neosh for $os $arch."; return 1; }
  glibc_ok || { step "This system's glibc (${glibc:-unknown}) is older than the prebuilt neosh needs ($release_glibc)."; return 1; }
  has curl || { step "curl is not installed, so no prebuilt neosh can be fetched."; return 1; }
  asset="neosh-$triple.tar.gz"
  work=$(mktemp -d "${TMPDIR:-/tmp}/neosh-install.XXXXXX") || fail "could not make a temporary directory"
  # The checksum first: a release without this asset has neither.
  if ! curl -fsSL "$release_url/$asset.sha256" -o "$work/sha256" 2>/dev/null; then
    rm -rf "$work"
    step "There is no prebuilt neosh release for $triple."
    return 1
  fi
  step "Downloading neosh for ${triple}…"
  curl -fsSL "$release_url/$asset" -o "$work/$asset" || { rm -rf "$work"; fail "could not download $release_url/$asset"; }
  want_sum=$(awk '{ print $1; exit }' "$work/sha256")
  got_sum=$(sha256 "$work/$asset") || { rm -rf "$work"; fail "neither shasum nor sha256sum is installed, so the download cannot be checked"; }
  [ -n "$want_sum" ] && [ "$want_sum" = "$got_sum" ] || { rm -rf "$work"; fail "$asset does not match its sha256 (expected $want_sum, got $got_sum); nothing was installed"; }
  tar -xzf "$work/$asset" -C "$work" || { rm -rf "$work"; fail "could not unpack $asset"; }
  grep -qaF "$usage_words" "$work/neosh" 2>/dev/null || { rm -rf "$work"; fail "$asset holds no neosh; nothing was installed"; }
  # NSH-133: one that cannot run here (a glibc too old) is built from source instead.
  "$work/neosh" --version >/dev/null 2>&1 || { rm -rf "$work"; step "The prebuilt neosh does not run on this system."; return 1; }
  # NSH-142: the one installed already is left as it is.
  new=$("$work/neosh" --version | awk '{ print $2 }')
  if [ "$mode" = update ] && ours && [ "$("$target" --version 2>/dev/null | awk '{ print $2 }')" = "$new" ]; then
    step "neosh $new is the newest."
    rm -rf "$work"
    return 0
  fi
  put "$work/neosh"
  rm -rf "$work"
}

# Run from a checkout, build it; piped from curl, use a release if there is one.
if [ "$mode" = update ]; then
  # NSH-142: only a release; a build from source is Cargo.toml's version, maybe older.
  status=0
  if [ -n "$source_only" ] || ! prebuilt; then
    step "neosh was not updated: there is no release for this machine. To build it from source: curl -fsSL $self_url | sh -s -- --source"
    status=1
  fi
  installed=1
elif [ -n "$here" ]; then
  installed=
elif [ -z "$source_only" ] && prebuilt; then
  installed=1
else
  [ -n "$source_only" ] || step "Building it from source instead."
  installed=
fi

if [ -z "$installed" ]; then
  cargo=$(command -v cargo 2>/dev/null || true)
  [ -n "$cargo" ] || { [ -x "$HOME/.cargo/bin/cargo" ] && cargo="$HOME/.cargo/bin/cargo"; } || true
  [ -n "$cargo" ] || fail "Rust is not installed. Get it from https://rustup.rs, then run this again."

  if [ -z "$here" ]; then
    has git || fail "git is not installed: $(hint git)"
    if [ -f "$clone_marker" ]; then
      step "Updating ${src_dir}…"
      git -C "$src_dir" pull --ff-only --quiet || fail "could not update $src_dir"
    elif [ -e "$src_dir" ]; then
      fail "$src_dir already exists and was not cloned by this script. Remove it, or set NEOSH_SRC."
    else
      step "Downloading neosh to ${src_dir}…"
      mkdir -p "$(dirname "$src_dir")"
      git clone --depth 1 --quiet "$repo_url" "$src_dir" || fail "could not clone $repo_url"
      touch "$clone_marker"
    fi
    here="$src_dir"
  fi

  step "Building neosh (the first build takes a minute or two)…"
  (cd "$here" && "$cargo" build --release --quiet) || fail "the build failed in $here"
  put "$here/target/release/neosh"
fi

# NSH-142: navi's installer, whether navi is there or not, says what it did.
if [ "$mode" = update ]; then
  [ -n "$want" ] || exit "$status"
  step "navi's installer, into $(show "$bin_dir")"
  work=$(scratch "${TMPDIR:-/tmp}") || exit 1
  if ! curl -fsSL "$navi_url" -o "$work/navi.sh" 2>/dev/null; then
    rm -rf "$work"
    step "navi was not updated: could not download $navi_url"
    exit 1
  fi
  navi_status=0
  NAVI_BIN_DIR="$bin_dir" sh "$work/navi.sh" </dev/null >"$work/log" 2>&1 || navi_status=1
  while IFS= read -r line; do [ -z "$line" ] || step "$line"; done <"$work/log"
  rm -rf "$work"
  [ "$navi_status" = 0 ] || step "navi was not updated: navi's installer failed. To try again: curl -fsSL $navi_url | sh"
  [ "$navi_status" = 0 ] || status=1
  exit "$status"
fi

# NSH-61, NSH-130: navi, then the extras.
for t in $want; do get "$t" || true; done

say ""
# NSH-80: neosh as the login shell, asked on the terminal (stdin may be this
# script, piped from curl); no unless yes.
login=
later() {
  say "To make it your login shell later (asks for your password):"
  say "  echo $target | sudo tee -a /etc/shells && chsh -s $target"
}
current=$(dscl . -read "/Users/${USER:-$(id -un)}" UserShell 2>/dev/null | awk '{print $2}') || current=
[ -n "$current" ] || current=$(getent passwd "${USER:-$(id -un)}" 2>/dev/null | cut -d: -f7) || current=
# Apps on macOS are handed SHELL as it was at login; launchd is told the new one.
tell_apps() {
  login=1
  if [ "$os" = Darwin ] && launchctl setenv SHELL "$target" 2>/dev/null; then
    say "New Terminal windows start neosh. An app already open (Ghostty, iTerm) does once you quit it (Cmd-Q) and open it again."
  else
    say "New terminal windows start neosh; apps already open may keep their shell until you log out and back in."
  fi
  # A running tmux server keeps the shell it started with; set-option never starts one.
  if has tmux && tmux set-option -g default-shell "$target" >/dev/null 2>&1; then
    say "New tmux windows start neosh too."
  fi
}
if [ "$current" = "$target" ]; then
  say "neosh is already your login shell."
  tell_apps
else
  answer=${NEOSH_LOGIN_SHELL:-}
  if [ -z "$answer" ] && { : </dev/tty; } 2>/dev/null; then
    printf 'Make neosh your login shell? It asks for your password. [y/N] '
    read -r answer </dev/tty || answer=
  fi
  case "$answer" in
    y | Y | yes)
      if grep -qxF "$target" /etc/shells || echo "$target" | sudo tee -a /etc/shells >/dev/null; then
        if chsh -s "$target"; then
          say "neosh is your login shell."
          tell_apps
        else
          later
        fi
      else
        say "neosh could not be added to /etc/shells."
        later
      fi
      ;;
    *) later ;;
  esac
fi

# NSH-128: what was done, and what was not and why.
say ""
[ -z "$got" ] || say "Installed: ${got#, }."
[ -z "$kept" ] || say "Already here: ${kept#, }."
[ -z "$missed" ] || say "Not installed:$missed"

# NSH-86: what to do next, last: neosh first, then ? inside it.
b='' e=''
if [ -t 1 ] && [ -z "${NO_COLOR:-}" ]; then b=$(printf '\033[1m') e=$(printf '\033[0m'); fi
item() { printf '  %s %s%-26s%s  %s\n' "$1" "$b" "$2" "$e" "$3"; }
say ""
say "${b}Next:${e}"
if [ -z "$on_path" ]; then
  case $bin_dir in "$HOME"/*) shown_dir="\$HOME/${bin_dir#"$HOME"/}" ;; *) shown_dir=$bin_dir ;; esac
  item 0. "export PATH=\"$shown_dir:\$PATH\"" "puts $(show "$bin_dir") on PATH; add it to your shell's startup file too"
fi
if [ -n "$login" ]; then item 1. neosh "start it (new terminals start it too)"; else item 1. neosh "start it"; fi
if have navi; then item 2. "? what is in this folder" "ask navi, from inside neosh"; else item 2. "? what is in this folder" "ask navi, from inside neosh (its setup installs navi first)"; fi
