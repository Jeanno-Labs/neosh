#!/bin/sh
# install.sh on machines it is not running on (NSH-128, NSH-130): each case
# a home of its own, `uname`, `getconf`, curl, brew, node, fzf and git stood
# in for on a PATH of only those and the basic tools, and the web served
# from files. Run by `cargo test` (tests/install.rs); KEEP=1 keeps the files.
#
#   sh tests/install_test.sh [case…]     cases: mac pi linux opts oldglibc update
#   TEST_SH=dash sh tests/install_test.sh  install.sh run by dash, as on Debian
set -u

here=$(cd "$(dirname "$0")/.." && pwd)
root=$(mktemp -d "${TMPDIR:-/tmp}/neosh-install-test.XXXXXX")
failed=0
outer=$PATH
[ -n "${KEEP:-}" ] || trap 'rm -rf "$root"' EXIT

# A program in $1 (a folder), made of the rest.
stub() {
  mkdir -p "$1"
  f="$1/$2"
  shift 2
  printf '#!/bin/sh\n%s\n' "$*" >"$f"
  chmod 755 "$f"
}

# A case: its home, its PATH (stand-ins, then the basic tools linked), and
# the web curl serves (each URL a file named for it).
box() {
  name=$1
  b="$root/$name"
  mkdir -p "$b/home" "$b/bin" "$b/sys" "$b/web" "$b/make"
  log="$b/log"
  : >"$log"
  for t in sh awk sed grep tr mkdir mktemp cp mv rm ln readlink chmod dirname basename cat tail head cut \
    tar gzip shasum sha256sum id env touch ls sort wc printf; do
    p=$(PATH=$outer command -v "$t" 2>/dev/null) && case $p in /*) ln -sf "$p" "$b/sys/$t" ;; esac
  done
  ln -sf "$(PATH=$outer command -v "${TEST_SH:-sh}")" "$b/sys/sh"
  # curl: logs the URL; `-w %{url_effective}` on releases/latest says v9.9.9.
  stub "$b/bin" curl "echo \"CURL \$*\" >> '$log'
out='' w='' url=''
while [ \$# -gt 0 ]; do case \$1 in -o) out=\$2; shift ;; -w) w=\$2; shift ;; -*) ;; *) url=\$1 ;; esac; shift; done
case \$url in */releases/latest) [ -n \"\$w\" ] && printf '%s' \"\${url%/latest}/tag/v9.9.9\"; exit 0 ;; esac
f='$b/web/'\$(printf '%s' \"\$url\" | sed 's|^[a-z]*://||; s|/|_|g')
[ -f \"\$f\" ] || exit 22
if [ -n \"\$out\" ]; then cp \"\$f\" \"\$out\"; else cat \"\$f\"; fi"
  stub "$b/bin" uname 'case $1 in -s) echo "$STUB_OS" ;; -m) echo "$STUB_ARCH" ;; esac'
  stub "$b/bin" getconf 'echo "glibc $STUB_GLIBC"'
  stub "$b/bin" sw_vers 'echo 15.1'
  stub "$b/bin" git 'echo "git version 2.39.5"'
  # A neosh release for each machine, and navi's and starship's installers.
  for triple in aarch64-apple-darwin x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu; do
    stub "$b/make/neosh-$triple" neosh '# neosh is a bash-compatible shell with navi inside
echo "neosh 9.9.9 (stand-in)"'
    tar -czf "$b/make/neosh-$triple.tar.gz" -C "$b/make/neosh-$triple" neosh
    serve "https://github.com/jeanno-labs/neosh/releases/latest/download/neosh-$triple.tar.gz" "$b/make/neosh-$triple.tar.gz"
    sum "$b/make/neosh-$triple.tar.gz" >"$b/make/s" && serve "https://github.com/jeanno-labs/neosh/releases/latest/download/neosh-$triple.tar.gz.sha256" "$b/make/s"
  done
  # navi's installer puts its single file in place: no Node (NSH-140).
  stub "$b/make" navi.sh "echo \"NAVI-INSTALLER NAVI_BIN_DIR=\$NAVI_BIN_DIR\" >> '$log'
mkdir -p \"\$NAVI_BIN_DIR\" && printf '#!/bin/sh\necho navi\n' > \"\$NAVI_BIN_DIR/navi\" && chmod 755 \"\$NAVI_BIN_DIR/navi\"
echo 'Try it: navi -p \"what is in this directory\"'"
  serve https://raw.githubusercontent.com/Jeanno-Labs/navi/main/navi/install.sh "$b/make/navi.sh"
  stub "$b/make" starship.sh "echo \"STARSHIP-INSTALLER \$*\" >> '$log'
[ \"\$1 \$2\" = '-y -b' ] && printf '#!/bin/sh\necho starship 1.27.0\n' > \"\$3/starship\" && chmod 755 \"\$3/starship\""
  serve https://starship.rs/install.sh "$b/make/starship.sh"
  PATH="$b/bin:$b/sys"
}

serve() { cp "$2" "$b/web/$(printf '%s' "$1" | sed 's|^[a-z]*://||; s|/|_|g')"; }
sum() { if [ -x "$b/sys/shasum" ]; then shasum -a 256 "$1"; else sha256sum "$1"; fi | awk -v n="$(basename "$1")" '{ print $1 "  " n }'; }

# nodejs.org's Node 22 for $1 (linux-arm64), and fzf's and carapace's releases for $2 (linux_arm64).
web_node() {
  d="$b/make/node-v22.9.9-$1"
  stub "$d/bin" node 'echo 22.9.9'
  stub "$d/bin" npm 'echo npm'
  stub "$d/bin" npx 'echo npx'
  tar -czf "$b/make/node-v22.9.9-$1.tar.gz" -C "$b/make" "node-v22.9.9-$1"
  { echo "0000  node-v22.9.9-$1.tar.xz"; sum "$b/make/node-v22.9.9-$1.tar.gz"; } >"$b/make/SHASUMS256.txt"
  serve https://nodejs.org/dist/latest-v22.x/SHASUMS256.txt "$b/make/SHASUMS256.txt"
  serve "https://nodejs.org/dist/latest-v22.x/node-v22.9.9-$1.tar.gz" "$b/make/node-v22.9.9-$1.tar.gz"
}
web_release() {
  stub "$b/make/fzf" fzf 'echo "9.9.9 (stand-in)"'
  tar -czf "$b/make/fzf-9.9.9-$1.tar.gz" -C "$b/make/fzf" fzf
  sum "$b/make/fzf-9.9.9-$1.tar.gz" >"$b/make/fzf_9.9.9_checksums.txt"
  serve "https://github.com/junegunn/fzf/releases/download/v9.9.9/fzf-9.9.9-$1.tar.gz" "$b/make/fzf-9.9.9-$1.tar.gz"
  serve https://github.com/junegunn/fzf/releases/download/v9.9.9/fzf_9.9.9_checksums.txt "$b/make/fzf_9.9.9_checksums.txt"
  stub "$b/make/carapace" carapace 'echo carapace'
  tar -czf "$b/make/carapace-bin_9.9.9_$1.tar.gz" -C "$b/make/carapace" carapace
  sum "$b/make/carapace-bin_9.9.9_$1.tar.gz" >"$b/make/carapace-bin_9.9.9_checksums.txt"
  serve "https://github.com/carapace-sh/carapace-bin/releases/download/v9.9.9/carapace-bin_9.9.9_$1.tar.gz" "$b/make/carapace-bin_9.9.9_$1.tar.gz"
  serve https://github.com/carapace-sh/carapace-bin/releases/download/v9.9.9/carapace-bin_9.9.9_checksums.txt "$b/make/carapace-bin_9.9.9_checksums.txt"
}

# Runs install.sh as curl pipes it, in the case's home; the output in $b/out.
run() {
  (cd "$b/home" && env -i HOME="$b/home" PATH="$PATH" USER=tester NEOSH_LOGIN_SHELL=no NEOSH_OS_RELEASE="$b/os-release" \
    STUB_OS="$STUB_OS" STUB_ARCH="$STUB_ARCH" STUB_GLIBC="${STUB_GLIBC:-}" "$@" sh -s <"$here/install.sh") >"$b/out" 2>&1
  echo $? >"$b/status"
}
run_update() {
  (cd "$b/home" && env -i HOME="$b/home" PATH="$PATH" USER=tester NEOSH_OS_RELEASE="$b/os-release" \
    STUB_OS="$STUB_OS" STUB_ARCH="$STUB_ARCH" STUB_GLIBC="${STUB_GLIBC:-}" "$@" sh -s -- --update <"$here/install.sh") >"$b/out" 2>&1
  echo $? >"$b/status"
}
run_args() {
  (cd "$b/home" && env -i HOME="$b/home" PATH="$PATH" USER=tester NEOSH_OS_RELEASE="$b/os-release" \
    STUB_OS="$STUB_OS" STUB_ARCH="$STUB_ARCH" STUB_GLIBC="${STUB_GLIBC:-}" sh "$here/install.sh" "$@") >"$b/out" 2>&1
  echo $? >"$b/status"
}

expect() {
  grep -qF -- "$1" "${2:-$b/out}" || { echo "FAIL $name: no \"$1\" in ${2:-output}:"; sed 's/^/    | /' "${2:-$b/out}"; failed=1; }
}
expect_not() {
  ! grep -qF -- "$1" "${2:-$b/out}" || { echo "FAIL $name: \"$1\" in ${2:-output}:"; sed 's/^/    | /' "${2:-$b/out}"; failed=1; }
}
# $1 comes before $2 in the output.
before() {
  a=$(grep -nF -- "$1" "$b/out" | head -n 1 | cut -d: -f1) z=$(grep -nF -- "$2" "$b/out" | tail -n 1 | cut -d: -f1)
  [ -n "$a" ] && [ -n "$z" ] && [ "$a" -lt "$z" ] || { echo "FAIL $name: \"$1\" not before \"$2\""; sed 's/^/    | /' "$b/out"; failed=1; }
}

# A Mac with Homebrew: everything by brew, but navi by its own installer.
case_mac() {
  box mac
  STUB_OS=Darwin STUB_ARCH=arm64
  mkdir -p "$b/brew/bin"
  stub "$b/brew/bin" brew "echo \"BREW \$*\" >> '$log'
d=\$(dirname \"\$0\")
case \$2 in
  node) printf '#!/bin/sh\necho 22.11.0\n' > \"\$d/node\" ;;
  fzf) printf '#!/bin/sh\necho \"0.75.0 (brew)\"\n' > \"\$d/fzf\" ;;
  starship) printf '#!/bin/sh\necho starship 1.27.0\n' > \"\$d/starship\" ;;
  carapace) printf '#!/bin/sh\n' > \"\$d/carapace\" ;;
  bash-completion@2) mkdir -p \"\$d/../share/bash-completion\" && : > \"\$d/../share/bash-completion/bash_completion\"; exit 0 ;;
esac
chmod 755 \"\$d/\$2\""
  PATH="$b/brew/bin:$PATH"
  run
  expect "  system           Darwin arm64, macOS 15.1"
  expect "  Homebrew         $b/brew/bin/brew"
  expect_not "  node "
  expect "  navi             missing → navi's installer, into ~/.local/bin"
  expect "  fzf              missing → Homebrew"
  expect "· Downloading neosh for aarch64-apple-darwin…"
  expect_not "BREW install node" "$log"
  expect "NAVI-INSTALLER NAVI_BIN_DIR=$b/home/.local/bin" "$log"
  for t in starship fzf carapace bash-completion@2; do expect "BREW install $t" "$log"; done
  expect "Installed: neosh 9.9.9, navi, starship 1.27.0, fzf 0.75.0, carapace, bash-completion."
  # navi's own "try it" is not shown; neosh first, then ?.
  expect_not "Try it"
  before "  0. export PATH=\"\$HOME/.local/bin:\$PATH\"" "  1. neosh"
  before "  1. neosh" "  2. ? what is in this folder"
  [ "$(cat "$b/status")" = 0 ] || { echo "FAIL mac: status $(cat "$b/status")"; failed=1; }
}

# NSH-130: a Raspberry Pi 4 on Debian bookworm, no Homebrew, apt's Node 18
# and fzf 0.38: fzf and carapace from their releases, starship by its
# installer, all in ~/.local/bin; bash-completion said. Node is left alone
# (NSH-140); --deps node gets Node 22 from nodejs.org.
case_pi() {
  box pi
  STUB_OS=Linux STUB_ARCH=aarch64 STUB_GLIBC=2.36
  printf '%s\n' 'PRETTY_NAME="Debian GNU/Linux 12 (bookworm)"' 'NAME="Debian GNU/Linux"' >"$b/os-release"
  stub "$b/usr" node 'echo 18.19.0'
  stub "$b/usr" fzf 'echo "0.38 (debian)"'
  stub "$b/usr" apt-get 'exit 1'
  PATH="$b/bin:$b/usr:$b/sys"
  web_node linux-arm64
  web_release linux_arm64
  run SSH_CONNECTION="1.2.3.4 5 6.7.8.9 22"
  cp "$b/out" "$root/pi-summary.txt"
  expect "  system           Linux aarch64, Debian GNU/Linux 12 (bookworm), glibc 2.36"
  expect "  Homebrew         none: programs go in ~/.local/bin, without sudo"
  expect "  apt              there (only said, never run: it needs sudo)"
  expect "  sudo             never run; you would need it for: bash-completion"
  expect "  over SSH         yes: fonts and colours are set in the terminal you connect from"
  expect "  neosh            missing → the latest release for aarch64-unknown-linux-gnu"
  expect_not "  node "
  expect "  fzf              0.38, older than 0.48 → its GitHub release, into ~/.local/bin"
  expect "  carapace         missing → its GitHub release, into ~/.local/bin"
  expect "  bash-completion  missing → not by this installer: sudo apt install bash-completion"
  expect_not "nodejs.org"
  expect "NAVI-INSTALLER NAVI_BIN_DIR=$b/home/.local/bin" "$log"
  expect "STARSHIP-INSTALLER -y -b $b/home/.local/bin" "$log"
  expect "· fzf 9.9.9 from github.com/junegunn/fzf, into ~/.local/bin"
  expect "· bash-completion is not installed: sudo apt install bash-completion"
  expect "Installed: neosh 9.9.9, navi, starship 1.27.0, fzf 9.9.9, carapace."
  expect "  bash-completion: sudo apt install bash-completion"
  [ -x "$b/home/.local/bin/fzf" ] || { echo "FAIL pi: no fzf"; failed=1; }
  expect_not "sudo apt install bash-completion" "$log"
  expect_not "Try it"
  run_args --deps node
  expect "· node-v22.9.9-linux-arm64 from nodejs.org, into ~/.local/share/neosh-node"
  expect "· node 22.9.9 is installed."
  [ "$(readlink "$b/home/.local/bin/node")" = "$b/home/.local/share/neosh-node/bin/node" ] || { echo "FAIL pi: node not linked"; failed=1; }
}

# x86_64 Linux, no Homebrew and no apt; carapace's release is missing, and
# the rest goes on.
case_linux() {
  box linux
  STUB_OS=Linux STUB_ARCH=x86_64 STUB_GLIBC=2.39
  printf '%s\n' 'PRETTY_NAME="Fedora Linux 41"' >"$b/os-release"
  web_release linux_amd64
  rm "$b/web/github.com_carapace-sh_carapace-bin_releases_download_v9.9.9_carapace-bin_9.9.9_checksums.txt"
  run
  expect "  system           Linux x86_64, Fedora Linux 41, glibc 2.39"
  expect_not "  node "
  expect "· Downloading neosh for x86_64-unknown-linux-gnu…"
  expect "· carapace was not installed: carapace 9.9.9 has no release for linux_amd64. To try again: curl -fsSL https://raw.githubusercontent.com/jeanno-labs/neosh/main/install.sh | sh -s -- --deps carapace"
  expect "  bash-completion: install bash-completion with your package manager"
  expect "Installed: neosh 9.9.9, navi, starship 1.27.0"
  before "Not installed:" "Next:"
}

# NSH-61, NSH-128, NSH-132: the opt-outs, --check, and --deps as setup runs it.
case_opts() {
  box opts
  STUB_OS=Linux STUB_ARCH=aarch64 STUB_GLIBC=2.36
  stub "$b/usr" node 'echo 22.1.0'
  PATH="$b/bin:$b/usr:$b/sys"
  web_release linux_arm64
  run NEOSH_INSTALL_NAVI=no NEOSH_INSTALL_EXTRAS=no
  expect "  navi             missing → left out (NEOSH_INSTALL_NAVI=no)"
  expect_not "  fzf "
  expect_not "NAVI-INSTALLER" "$log"
  expect "  navi: left out (NEOSH_INSTALL_NAVI=no); to install it: curl -fsSL https://raw.githubusercontent.com/Jeanno-Labs/navi/main/navi/install.sh | sh"
  expect "  2. ? what is in this folder    ask navi, from inside neosh (its setup installs navi first)"
  run_args --check
  expect "neosh's installer: checking this system first."
  expect_not "Downloading"
  run_args --deps navi fzf
  expect_not "checking this system"
  expect "· navi's installer, into ~/.local/bin"
  expect "· fzf 9.9.9 from github.com/junegunn/fzf, into ~/.local/bin"
  expect_not "Next:"
  [ "$(cat "$b/status")" = 0 ] || { echo "FAIL opts: --deps status $(cat "$b/status")"; failed=1; }
  run_args --deps bash-completion
  [ "$(cat "$b/status")" = 1 ] || { echo "FAIL opts: --deps bash-completion should fail"; failed=1; }
  run_args --deps zsh
  expect "--deps: zsh is not one of"
}

# NSH-133: a glibc older than the release needs: built from source.
case_oldglibc() {
  box oldglibc
  STUB_OS=Linux STUB_ARCH=aarch64 STUB_GLIBC=2.31
  run NEOSH_INSTALL_NAVI=no NEOSH_INSTALL_EXTRAS=no
  expect "  neosh            missing → built from source (needs Rust and git)"
  expect "· This system's glibc (2.31) is older than the prebuilt neosh needs (2.35)."
  expect "Rust is not installed"
}

# NSH-142: --update, piped: neosh and navi only, a line each, nothing asked.
case_update() {
  box update
  STUB_OS=Darwin STUB_ARCH=arm64
  stub "$b/home/.local/bin" neosh '# neosh is a bash-compatible shell with navi inside
echo "neosh 9.9.8 (older)"'
  run_update
  expect "· Downloading neosh for aarch64-apple-darwin…"
  expect "· Updated neosh 9.9.8 → 9.9.9."
  expect "· navi's installer, into ~/.local/bin"
  expect "· Try it: navi -p"
  expect "NAVI-INSTALLER NAVI_BIN_DIR=$b/home/.local/bin" "$log"
  expect_not "checking this system"
  expect_not "login shell"
  expect_not "Next:"
  expect_not "STARSHIP-INSTALLER" "$log"
  [ "$(cat "$b/status")" = 0 ] || { echo "FAIL update: status $(cat "$b/status")"; failed=1; }
  run_update
  expect "· neosh 9.9.9 is the newest."
  expect_not "Updated neosh"
  run_update NEOSH_INSTALL_NAVI=no
  expect_not "navi's installer"
  [ "$(cat "$b/status")" = 0 ] || { echo "FAIL update: NEOSH_INSTALL_NAVI=no status $(cat "$b/status")"; failed=1; }
  stub "$b/make" navi.sh 'echo "no release for this computer"; exit 1'
  serve https://raw.githubusercontent.com/Jeanno-Labs/navi/main/navi/install.sh "$b/make/navi.sh"
  run_update
  expect "· no release for this computer"
  expect "· navi was not updated: navi's installer failed."
  [ "$(cat "$b/status")" = 1 ] || { echo "FAIL update: a failed navi should exit 1, not $(cat "$b/status")"; failed=1; }
  # No release for this machine: neosh is left as it is, never built from source.
  STUB_OS=Linux STUB_ARCH=aarch64 STUB_GLIBC=2.31
  run_update NEOSH_INSTALL_NAVI=no
  expect "· neosh was not updated: there is no release for this machine. To build it from source:"
  expect_not "Building"
  expect_not "Rust is not installed"
  [ "$(cat "$b/status")" = 1 ] || { echo "FAIL update: no release should exit 1, not $(cat "$b/status")"; failed=1; }
}

cases=${*:-mac pi linux opts oldglibc update}
for c in $cases; do "case_$c"; done
[ -z "${KEEP:-}" ] || echo "kept in $root"
[ "$failed" = 0 ] && echo "install.sh: all cases passed ($cases)"
exit "$failed"
