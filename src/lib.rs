use std::collections::{BTreeMap, BTreeSet};

pub type Set = BTreeSet<String>;

/// (id, kind, rough RAM MiB, packages). RAM figures are estimates, not requirements.
pub const CATALOG: &[(&str, &str, u32, &str)] = &[
    ("kde", "desktop", 4096, "plasma-meta plasma-desktop plasma-workspace kwin plasma-login-manager cachyos-kde-settings cachyos-emerald-kde-theme-git cachyos-nord-kde-theme-git"),
    ("gnome", "desktop", 4096, "gnome-shell gnome-session mutter gnome-control-center cachyos-gnome-settings"),
    ("cinnamon", "desktop", 2048, "cinnamon"),
    ("cosmic", "desktop", 4096, "cosmic-session cosmic-comp"),
    ("budgie", "desktop", 2048, "budgie-desktop"),
    ("deepin", "desktop", 4096, "deepin-session-ui"),
    ("xfce", "desktop", 1024, "xfce4-session xfwm4 xfce4-panel xfdesktop cachyos-xfce-settings"),
    ("mate", "desktop", 1024, "mate-session-manager marco mate-panel"),
    ("lxqt", "desktop", 1024, "lxqt-session lxqt-panel"),
    ("lxde", "desktop", 512, "lxde-common lxsession lxpanel"),
    ("enlightenment", "desktop", 768, "enlightenment"),
    ("moksha", "desktop", 768, "moksha moksha-git"),
    ("lumina", "desktop", 768, "lumina-desktop lumina-desktop-git"),
    ("openbox", "x11-wm", 256, "openbox cachyos-openbox-settings"),
    ("fluxbox", "x11-wm", 256, "fluxbox"),
    ("icewm", "x11-wm", 256, "icewm"),
    ("jwm", "x11-wm", 128, "jwm"),
    ("fvwm", "x11-wm", 256, "fvwm fvwm3"),
    ("windowmaker", "x11-wm", 256, "windowmaker"),
    ("afterstep", "x11-wm", 256, "afterstep afterstep-git"),
    ("blackbox", "x11-wm", 128, "blackbox"),
    ("pekwm", "x11-wm", 256, "pekwm"),
    ("sawfish", "x11-wm", 256, "sawfish sawfish-git"),
    ("bspwm", "x11-wm", 256, "bspwm"),
    ("i3", "x11-wm", 256, "i3-wm cachyos-i3wm-settings"),
    ("awesome", "x11-wm", 256, "awesome"),
    ("dwm", "x11-wm", 128, "dwm"),
    ("xmonad", "x11-wm", 256, "xmonad"),
    ("herbstluftwm", "x11-wm", 256, "herbstluftwm"),
    ("spectrwm", "x11-wm", 256, "spectrwm"),
    ("qtile", "x11-wm", 512, "qtile cachyos-qtile-settings"),
    ("wmii", "x11-wm", 128, "wmii wmii-git"),
    ("cwm", "x11-wm", 128, "cwm"),
    ("2bwm", "x11-wm", 128, "2bwm"),
    ("berry", "x11-wm", 128, "berry berry-git"),
    ("twm", "x11-wm", 128, "xorg-twm"),
    ("vtwm", "x11-wm", 128, "vtwm vtwm-git"),
    ("vxwm", "x11-wm", 128, "vxwm-git"),
    ("hyprland", "wayland", 2048, "hyprland cachyos-hyprland-settings"),
    ("sway", "wayland", 512, "sway"),
    ("wayfire", "wayland", 1024, "wayfire wayfire-desktop-git cachyos-wayfire-settings"),
    ("river", "wayland", 512, "river river-classic"),
    ("labwc", "wayland", 512, "labwc"),
    ("weston", "wayland", 512, "weston"),
    ("niri", "wayland", 1024, "niri cachyos-niri-settings"),
    ("dwl", "wayland", 256, "dwl dwl-git"),
    ("hikari", "wayland", 512, "hikari"),
    ("cage", "wayland", 256, "cage"),
    ("mangowc", "wayland", 512, "mangowc mangowc-git mangowm-git"),
    ("sddm", "display-manager", 256, "sddm cachyos-themes-sddm"),
    ("lightdm", "display-manager", 128, "lightdm lightdm-gtk-greeter"),
    ("gdm", "display-manager", 512, "gdm"),
    ("greetd", "display-manager", 64, "greetd"),
    ("ly", "display-manager", 64, "ly"),
];

/// Never removed, and neither is anything they depend on.
pub const PROTECTED: &str = "base linux linux-lts linux-zen linux-cachyos linux-firmware grub limine systemd pacman sudo polkit pipewire wireplumber networkmanager bluez mesa nvidia nvidia-utils cachyos-settings kdenlive";

#[derive(Default, Clone)]
pub struct Pkg {
    pub explicit: bool,
    pub deps: Vec<String>,
    pub provides: Vec<String>,
    pub groups: Vec<String>,
}
pub type Db = BTreeMap<String, Pkg>;

fn bare(s: &str) -> String {
    s.split(['<', '>', '=']).next().unwrap_or(s).to_string()
}

/// Parses `LC_ALL=C pacman -Qi`.
pub fn parse_qi(text: &str) -> Db {
    let (mut db, mut name, mut key) = (Db::new(), String::new(), String::new());
    for line in text.lines() {
        let value = match line.split_once(" : ") {
            Some((k, v)) if !line.starts_with(' ') => {
                key = k.trim().to_string();
                v.trim()
            }
            _ => line.trim(),
        };
        if key == "Name" && !value.is_empty() {
            name = value.to_string();
            db.insert(name.clone(), Pkg::default());
        }
        let Some(p) = db.get_mut(&name) else { continue };
        let list = || value.split_whitespace().filter(|v| *v != "None").map(bare);
        match key.as_str() {
            "Depends On" => p.deps.extend(list()),
            "Provides" => p.provides.extend(list()),
            "Groups" => p.groups.extend(list()),
            "Install Reason" if value.starts_with("Explicitly") => p.explicit = true,
            _ => {}
        }
    }
    db
}

/// Installed packages that satisfy a dependency name (version limits ignored: keeps more).
fn providers<'a>(db: &'a Db, dep: &'a str) -> impl Iterator<Item = &'a String> {
    db.iter().filter(move |(n, p)| *n == dep || p.provides.iter().any(|x| x == dep)).map(|(n, _)| n)
}

pub fn closure(db: &Db, roots: &Set) -> Set {
    let mut seen = Set::new();
    let mut todo: Vec<String> = roots.iter().filter(|r| db.contains_key(*r)).cloned().collect();
    while let Some(n) = todo.pop() {
        if seen.insert(n.clone()) {
            for d in &db[&n].deps {
                todo.extend(providers(db, d).cloned());
            }
        }
    }
    seen
}

/// Installed packages belonging to a catalogue entry.
pub fn members(db: &Db, id: &str) -> Set {
    let Some(e) = CATALOG.iter().find(|e| e.0 == id) else { return Set::new() };
    let mut out: Set = e.3.split(' ').filter(|p| db.contains_key(*p)).map(String::from).collect();
    if id == "kde" {
        // Package groups reported by pacman, never name prefixes.
        out.extend(db.iter().filter(|(_, p)| p.groups.iter().any(|g| g == "plasma" || g.starts_with("kde-"))).map(|(n, _)| n.clone()));
    }
    out
}

pub struct Plan {
    pub remove: Set,
    pub held: Set,
}

pub fn plan(db: &Db, remove_ids: &[String]) -> Plan {
    let targets: Set = remove_ids.iter().flat_map(|i| members(db, i)).collect();
    let mut roots: Set = PROTECTED.split(' ').map(String::from).collect();
    roots.extend(db.iter().filter(|(n, p)| p.explicit && !targets.contains(*n)).map(|(n, _)| n.clone()));
    for e in CATALOG.iter().filter(|e| !remove_ids.iter().any(|r| r == e.0)) {
        roots.extend(members(db, e.0).difference(&targets).cloned());
    }
    let safe = closure(db, &roots);
    let mut remove: Set = closure(db, &targets).difference(&safe).cloned().collect();
    // Drop anything still needed by a package that stays, until nothing changes.
    loop {
        let needed = closure(db, &db.keys().filter(|n| !remove.contains(*n)).cloned().collect());
        let before = remove.len();
        remove.retain(|n| !needed.contains(n));
        if remove.len() == before {
            break;
        }
    }
    let held = targets.difference(&remove).cloned().collect();
    Plan { remove, held }
}

pub fn is_cachyos(os_release: &str) -> bool {
    os_release.lines().any(|l| l.trim().trim_start_matches("ID=").trim_matches('"') == "cachyos" && l.starts_with("ID="))
}

pub fn ram_mib(meminfo: &str) -> u32 {
    meminfo.lines().find(|l| l.starts_with("MemTotal:")).and_then(|l| l.split_whitespace().nth(1)).and_then(|k| k.parse::<u32>().ok()).map_or(0, |k| k / 1024)
}

pub fn ram_advice(mib: u32) -> &'static str {
    match mib {
        0 => "RAM unknown",
        1..=1023 => "Under 1 GiB: use a light window manager; consider removing full desktops",
        1024..=2047 => "1-2 GiB: LXQt, LXDE, Xfce, MATE or a window manager",
        2048..=4095 => "2-4 GiB: light desktops run well; Plasma and GNOME will be tight",
        _ => "4 GiB or more: every catalogued environment is an option",
    }
}
