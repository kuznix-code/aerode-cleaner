# aerode-cleaner

Aero-styled Rust TUI that removes desktop environments, window managers and display managers on Arch Linux and CachyOS.

**v0.1.0 is early.** It is tested with unit tests and real pacman in a throwaway root, not yet on a real Arch or CachyOS install or VM. Snapshot first.

## Build and install
    cargo build --release      # needs a recent Rust (tested with 1.97)
    sudo install -Dm755 target/release/aerode-cleaner /usr/bin/aerode-cleaner

## Use
    aerode-cleaner                  # TUI (preview only unless root)
    aerode-cleaner plan kde         # dry run
    sudo aerode-cleaner remove kde  # full KDE Plasma removal
    sudo aerode-cleaner dm lightdm  # or sddm: install, check, enable
    sudo aerode-cleaner tty         # move to tty8, survives the desktop closing
    aerode-cleaner list | ram | orphans

TUI keys: arrows, Space mark, `/` search, `i` installed only, `K` KDE removal, Enter review, `q` quit.

If you closed the graphical session, start it again with `sudo systemctl start display-manager` or reboot.
If the tty handoff fails, press Ctrl+Alt+F3, log in and run `sudo aerode-cleaner`.

## Safety
- Kdenlive, its dependency tree, core system packages and your other explicitly installed apps are kept.
- Shared dependencies stay while anything that stays needs them.
- Never uses `-Rdd`, `--nodeps` or cascade. pacman must agree on the exact package set.
- Blocks if no login session would remain, or the enabled display manager would be removed.
- Requires typing YES. Saves package lists to `/var/log/aerode-cleaner/`. No upgrades, reboots or home directory changes.

## RAM recommendations (rough estimates)
| RAM | Suggestion |
|---|---|
| under 1 GiB | a light window manager; consider removing full desktops |
| 1-2 GiB | LXQt, LXDE, Xfce, MATE or a window manager |
| 2-4 GiB | light desktops; Plasma and GNOME will be tight |
| 4 GiB+ | anything in the catalogue |

The tool only advises; it never removes anything because of RAM.

## Catalogue
See `CATALOG` in `src/lib.rs`. Package names are candidates: only what pacman reports as installed is touched. CachyOS settings package names were checked against [CachyOS-PKGBUILDS](https://github.com/CachyOS/CachyOS-PKGBUILDS).

References: [Desktop environment](https://wiki.archlinux.org/title/Desktop_Environment), [Window manager](https://wiki.archlinux.org/title/WM), [Wayland](https://wiki.archlinux.org/title/Wayland), [Plasma Login Manager](https://wiki.archlinux.org/title/Plasma_login_manager), [CachyOS desktops](https://wiki.cachyos.org/installation/desktop_environments/), [systemd-run](https://man.archlinux.org/man/systemd-run.1).

## Not done yet
Per-package manual selection, settings screen, Snapper integration, interrupted-run recovery, version and repo/AUR/maintenance columns, disk size estimate, VM integration tests, and a complete catalogue (e.g. Pantheon, UKUI, Trinity, Sugar are missing).

## Tests
    cargo test
    cargo build --release && sudo bash tests/pacman.sh   # needs pacman and bsdtar; uses a temporary root

MIT license.
