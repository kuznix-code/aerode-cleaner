#!/usr/bin/env bash
# Real pacman against a throwaway root. Run as root (needs pacman and bsdtar).
set -euo pipefail
bin=$(realpath "${1:-target/release/aerode-cleaner}")
r=$(mktemp -d); w=$(mktemp -d); trap 'rm -rf "$r" "$w"' EXIT
mkdir -p "$r/var/lib/pacman" "$r/etc"
pkg() { # name group session-file deps...
  local n=$1 g=$2 s=$3; shift 3; local d="$w/$n"; mkdir -p "$d"
  { printf 'pkgname = %s\npkgver = 1-1\npkgdesc = t\narch = any\nsize = 1\n' "$n"
    [ "$g" = - ] || echo "group = $g"
    for x in "$@"; do echo "depend = $x"; done; } > "$d/.PKGINFO"
  if [ "$s" != - ]; then mkdir -p "$d/usr/share/xsessions"; echo x > "$d/usr/share/xsessions/$s"; fi
  (cd "$d" && shopt -s dotglob && bsdtar -cf "$w/$n-1-1-any.pkg.tar" *)
}
p() { pacman --root "$r" --dbpath "$r/var/lib/pacman" --logfile "$w/log" --noconfirm "$@"; }
pkg kio - -; pkg kdenlive kde-multimedia - kio
pkg plasma-desktop plasma plasma.desktop kio; pkg xfce4-session xfce4 xfce.desktop
p -U "$w"/*.pkg.tar >/dev/null
p -D --asdeps kio >/dev/null
"$bin" --root "$r" plan kde
echo YES | "$bin" --root "$r" remove kde
! p -Q plasma-desktop 2>/dev/null
p -Q kdenlive kio xfce4-session
if "$bin" --root "$r" plan xfce; then echo "FAIL: removed last session"; exit 1; fi
echo "INTEGRATION PASS"
