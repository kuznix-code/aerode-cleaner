use aerode_cleaner::*;

fn db(spec: &[(&str, bool, &str, &str)]) -> Db {
    spec.iter().map(|(n, e, d, g)| {
        let words = |s: &str| s.split_whitespace().map(String::from).collect();
        (n.to_string(), Pkg { explicit: *e, deps: words(d), groups: words(g), provides: vec![] })
    }).collect()
}

fn system() -> Db {
    db(&[
        ("plasma-desktop", true, "kio kwin", "plasma"),
        ("kwin", false, "", "plasma"),
        ("kio", false, "", ""),
        ("kdenlive", true, "kio", "kde-multimedia"),
        ("xfce4-session", true, "gtk3", "xfce4"),
        ("gtk3", false, "", ""),
        ("krita", true, "", ""),
    ])
}

#[test]
fn kde_removal_keeps_kdenlive_and_shared_libs() {
    let p = plan(&system(), &["kde".into()]);
    assert_eq!(p.remove, ["kwin", "plasma-desktop"].map(String::from).into());
    assert!(p.held.contains("kdenlive"));
}

#[test]
fn xfce_removal_leaves_kde_alone() {
    let p = plan(&system(), &["xfce".into()]);
    assert_eq!(p.remove, ["gtk3", "xfce4-session"].map(String::from).into());
}

#[test]
fn package_needed_by_an_app_is_held() {
    let mut d = system();
    d.get_mut("krita").unwrap().deps.push("kwin".into());
    let p = plan(&d, &["kde".into()]);
    assert!(p.held.contains("kwin") && !p.remove.contains("kwin"));
}

#[test]
fn parses_pacman_output() {
    let d = parse_qi("Name            : a\nProvides        : v=1\nDepends On      : b>=2  c\n                  d\nInstall Reason  : Explicitly installed\n");
    assert!(d["a"].explicit);
    assert_eq!(d["a"].deps, ["b", "c", "d"]);
    assert_eq!(d["a"].provides, ["v"]);
}

#[test]
fn distro_and_ram() {
    assert!(is_cachyos("NAME=x\nID=cachyos\n"));
    assert!(!is_cachyos("ID=arch\n"));
    assert_eq!(ram_mib("MemTotal:  1048576 kB\n"), 1024);
    assert!(ram_advice(900).starts_with("Under"));
}
