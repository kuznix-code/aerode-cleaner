use aerode_cleaner::*;
use ratatui::{crossterm::event::{self, Event, KeyCode, KeyEventKind}, layout::*, style::*, text::Line, widgets::*, Frame};
use std::{error::Error, fs, io::Write, process::Command};

type R<T> = Result<T, Box<dyn Error>>;

struct Pac(Option<String>);
impl Pac {
    fn cmd(&self) -> Command {
        let mut c = Command::new("pacman");
        c.env("LC_ALL", "C");
        if let Some(r) = &self.0 {
            c.args(["--root", r, "--dbpath", &format!("{r}/var/lib/pacman")]);
        }
        c
    }
    fn out(&self, args: &[&str]) -> R<String> {
        let o = self.cmd().args(args).output()?;
        if !o.status.success() {
            return Err(format!("pacman {args:?}: {}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)).into());
        }
        Ok(String::from_utf8(o.stdout)?)
    }
    fn path(&self, p: &str) -> String {
        format!("{}{p}", self.0.as_deref().unwrap_or(""))
    }
}

fn run(program: &str, args: &[&str]) -> R<()> {
    if !Command::new(program).args(args).status()?.success() {
        return Err(format!("{program} {args:?} failed").into());
    }
    Ok(())
}

fn ask(question: &str) -> R<bool> {
    print!("{question} Type YES to continue: ");
    std::io::stdout().flush()?;
    let mut s = String::new();
    std::io::stdin().read_line(&mut s)?;
    Ok(s.trim() == "YES")
}

fn is_root() -> bool {
    Command::new("id").arg("-u").output().is_ok_and(|o| o.stdout == b"0\n")
}

/// At least one login session must belong to a package that stays.
fn session_survives(pac: &Pac, remove: &Set) -> bool {
    ["/usr/share/xsessions", "/usr/share/wayland-sessions"].iter().filter_map(|d| fs::read_dir(pac.path(d)).ok()).flatten().flatten().any(|f| {
        pac.out(&["-Qqo", &f.path().to_string_lossy()]).is_ok_and(|owner| !remove.contains(owner.trim()))
    })
}

fn current_dm(pac: &Pac) -> Option<String> {
    let link = fs::read_link(pac.path("/etc/systemd/system/display-manager.service")).ok()?;
    Some(link.file_stem()?.to_string_lossy().into_owned())
}

fn apply(pac: &Pac, db: &Db, ids: &[String], dry: bool) -> R<()> {
    let p = plan(db, ids);
    println!("\nRemove ({}): {:?}\nHeld back for safety: {:?}", p.remove.len(), p.remove, p.held);
    if p.remove.is_empty() {
        println!("Nothing to remove.");
        return Ok(());
    }
    if !session_survives(pac, &p.remove) {
        return Err("blocked: no login session would remain".into());
    }
    if let Some(dm) = current_dm(pac) {
        let pkg = if dm == "plasmalogin" { "plasma-login-manager" } else { &dm };
        if p.remove.contains(pkg) {
            return Err(format!("blocked: {dm} is the enabled display manager; run `aerode-cleaner dm lightdm` first").into());
        }
    }
    // Let libalpm confirm the exact set. No -s, -c or -dd, so nothing cascades.
    let mut args = vec!["-R", "--print", "--print-format", "%n", "--"];
    args.extend(p.remove.iter().map(String::as_str));
    let solved: Set = pac.out(&args)?.lines().map(String::from).collect();
    if solved != p.remove {
        return Err(format!("blocked: pacman would remove a different set: {solved:?}").into());
    }
    println!("pacman agrees with this transaction.");
    if dry {
        return Ok(());
    }
    if !is_root() {
        return Err("root is required".into());
    }
    if fs::metadata(pac.path("/var/lib/pacman/db.lck")).is_ok() {
        return Err("pacman database is locked".into());
    }
    let stamp = std::time::UNIX_EPOCH.elapsed()?.as_secs();
    let dir = pac.path(&format!("/var/log/aerode-cleaner/{stamp}"));
    fs::create_dir_all(&dir)?;
    fs::write(format!("{dir}/installed.txt"), pac.out(&["-Q"])?)?;
    fs::write(format!("{dir}/explicit.txt"), pac.out(&["-Qqe"])?)?;
    fs::write(format!("{dir}/removed.txt"), p.remove.iter().map(|s| format!("{s}\n")).collect::<String>())?;
    println!("Backups: {dir}");
    if !ask("Remove these packages?")? {
        return Ok(());
    }
    // Stop the graphical session only from the dedicated TTY, where we survive it.
    let on_tty = std::env::var_os("AERODE_TTY").is_some();
    if on_tty && ask("Close the graphical session now? Save your work first.")? {
        run("systemctl", &["stop", "display-manager.service"])?;
    }
    let mut c = pac.cmd();
    c.args(["-R", "--noconfirm", "--"]).args(&p.remove);
    let ok = c.status()?.success();
    let kdenlive_ok = !db.contains_key("kdenlive") || pac.out(&["-Dk"]).is_ok() && pac.out(&["-Q", "kdenlive"]).is_ok();
    if !ok || !kdenlive_ok {
        return Err(format!("removal or verification failed; see {dir}").into());
    }
    println!("Done and verified. No reboot was performed.");
    Ok(())
}

fn switch_dm(pac: &Pac, name: &str) -> R<()> {
    let pkgs: &[&str] = match name {
        "lightdm" => &["lightdm", "lightdm-gtk-greeter"],
        "sddm" => &["sddm"],
        _ => return Err("choose lightdm or sddm".into()),
    };
    if !is_root() || pac.0.is_some() {
        return Err("run as root on the real system".into());
    }
    let mut args = vec!["-S", "--needed", "--"];
    args.extend(pkgs);
    if !pac.cmd().args(&args).status()?.success() {
        return Err("install failed; the old display manager is unchanged".into());
    }
    for f in [format!("/usr/bin/{name}"), format!("/usr/lib/systemd/system/{name}.service")] {
        fs::metadata(&f).map_err(|_| format!("missing {f}; nothing was enabled"))?;
    }
    run("systemctl", &["enable", "--force", &format!("{name}.service")])
}

fn handoff() -> R<()> {
    if !is_root() {
        return Err("root is required".into());
    }
    let exe = std::env::current_exe()?;
    run("systemd-run", &["--unit=aerode-tty", "--collect", "-p", "Type=exec", "-p", "StandardInput=tty", "-p", "StandardOutput=tty", "-p", "TTYPath=/dev/tty8", "-p", "TTYReset=yes", "-p", "Conflicts=getty@tty8.service", "--setenv=TERM=linux", "--setenv=AERODE_TTY=1", &exe.to_string_lossy()])?;
    run("chvt", &["8"]).map_err(|e| format!("{e}. Manual fallback: press Ctrl+Alt+F3, log in, run sudo aerode-cleaner").into())
}

struct App {
    cursor: usize,
    query: String,
    searching: bool,
    marked: Set,
    installed_only: bool,
}

fn visible<'a>(a: &App, db: &Db) -> Vec<&'a (&'a str, &'a str, u32, &'a str)> {
    CATALOG.iter().filter(|e| (e.0.contains(&a.query) || e.1.contains(&a.query)) && (!a.installed_only || !members(db, e.0).is_empty())).collect()
}

fn draw(f: &mut Frame, a: &App, db: &Db, ram: u32, info: &str) {
    let truecolor = std::env::var("COLORTERM").is_ok_and(|v| v.contains("truecolor") || v.contains("24bit"));
    let (sky, glass, text) = if truecolor { (Color::Rgb(90, 190, 245), Color::Rgb(10, 36, 66), Color::Rgb(225, 245, 255)) } else { (Color::Cyan, Color::Blue, Color::White) };
    let [head, body, foot] = Layout::vertical([Constraint::Length(3), Constraint::Min(3), Constraint::Length(4)]).areas(f.area());
    f.render_widget(Block::new().style(Style::new().bg(glass).fg(text)), f.area());
    let title = "°o○ AeroDE Cleaner ○o°";
    let banner: Vec<Line> = (0..3u8).map(|i| {
        let bg = if truecolor { Color::Rgb(40 - i * 10, 150 - i * 35, 220 - i * 40) } else { Color::Blue };
        Line::from(if i == 1 { title } else { "" }).style(Style::new().bg(bg).fg(Color::White).bold()).centered()
    }).collect();
    f.render_widget(Paragraph::new(banner), head);
    let border = if truecolor { BorderType::Rounded } else { BorderType::Plain };
    let block = |t: String| Block::bordered().border_type(border).border_style(Style::new().fg(sky)).title(t);
    let items: Vec<ListItem> = visible(a, db).iter().map(|e| {
        let n = members(db, e.0).len();
        let mark = if a.marked.contains(e.0) { "[REMOVE]" } else { "[ keep ]" };
        let fit = if ram >= e.2 { "✓" } else { "!" };
        ListItem::new(format!("{mark} {:<14} {:<16} {:>2} installed  ~{:>4} MiB {fit}", e.0, e.1, n, e.2))
    }).collect();
    let list = List::new(items).block(block(format!(" Catalogue  search: {} ", a.query))).highlight_style(Style::new().bg(sky).fg(Color::Black).bold()).highlight_symbol("▶ ");
    f.render_stateful_widget(list, body, &mut ListState::default().with_selected(Some(a.cursor)));
    let help = format!("{info} | {ram} MiB: {}\n↑↓ move  Space mark  / search  i installed only  K full KDE removal  Enter review  q quit", ram_advice(ram));
    f.render_widget(Paragraph::new(help).wrap(Wrap { trim: true }), foot);
}

fn tui(db: &Db, ram: u32, info: &str) -> R<Option<Vec<String>>> {
    let mut a = App { cursor: 0, query: String::new(), searching: false, marked: Set::new(), installed_only: false };
    let mut term = ratatui::init();
    let result = loop {
        term.draw(|f| draw(f, &a, db, ram, info))?;
        let Event::Key(k) = event::read()? else { continue };
        if k.kind != KeyEventKind::Press {
            continue;
        }
        let len = visible(&a, db).len();
        match k.code {
            KeyCode::Up => a.cursor = a.cursor.saturating_sub(1),
            KeyCode::Down => a.cursor = (a.cursor + 1).min(len.saturating_sub(1)),
            KeyCode::Esc => { a.searching = false; a.query.clear(); a.cursor = 0 }
            KeyCode::Enter if a.searching => a.searching = false,
            KeyCode::Backspace if a.searching => { a.query.pop(); a.cursor = 0 }
            KeyCode::Char(c) if a.searching => { a.query.push(c); a.cursor = 0 }
            KeyCode::Char('/') => a.searching = true,
            KeyCode::Char('i') => { a.installed_only = !a.installed_only; a.cursor = 0 }
            KeyCode::Char(' ') => {
                if let Some(e) = visible(&a, db).get(a.cursor) {
                    if !a.marked.remove(e.0) {
                        a.marked.insert(e.0.to_string());
                    }
                }
            }
            KeyCode::Char('K') => break Some(vec!["kde".into()]),
            KeyCode::Enter => break Some(a.marked.iter().cloned().collect()),
            KeyCode::Char('q') => break None,
            _ => {}
        }
    };
    ratatui::restore();
    Ok(result)
}

fn main() -> R<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut root = None;
    if args.first().is_some_and(|a| a == "--root") && args.len() > 1 {
        root = args.drain(..2).nth(1);
    }
    let pac = Pac(root);
    let cmd = args.first().cloned().unwrap_or_default();
    let ram = ram_mib(&fs::read_to_string("/proc/meminfo").unwrap_or_default());
    match cmd.as_str() {
        "help" | "--help" => println!("aerode-cleaner [--root DIR] [list | ram | plan ID.. | remove ID.. | orphans | dm lightdm|sddm | tty]"),
        "ram" => println!("{ram} MiB: {}", ram_advice(ram)),
        "tty" => handoff()?,
        "dm" => switch_dm(&pac, args.get(1).map_or("", String::as_str))?,
        _ => {
            let db = parse_qi(&pac.out(&["-Qi"])?);
            let distro = if is_cachyos(&fs::read_to_string(pac.path("/etc/os-release")).unwrap_or_default()) { "CachyOS" } else { "Arch" };
            let dm = current_dm(&pac).unwrap_or_else(|| "none".into());
            let ids = args.get(1..).unwrap_or_default();
            if let Some(bad) = ids.iter().find(|i| !CATALOG.iter().any(|e| e.0 == *i)) {
                return Err(format!("unknown id: {bad}").into());
            }
            match cmd.as_str() {
                "list" => CATALOG.iter().for_each(|e| println!("{:<14} {:<16} installed: {:?}", e.0, e.1, members(&db, e.0))),
                "orphans" => print!("{}", pac.out(&["-Qdtq"]).unwrap_or_else(|_| "No orphans\n".into())),
                "plan" => apply(&pac, &db, ids, true)?,
                "remove" => apply(&pac, &db, ids, false)?,
                "" => {
                    if let Some(sel) = tui(&db, ram, &format!("{distro}, display manager: {dm}"))? {
                        apply(&pac, &db, &sel, !is_root())?;
                        if std::env::var_os("AERODE_TTY").is_some() {
                            ask("Finished.")?;
                        }
                    }
                }
                _ => return Err("unknown command; try --help".into()),
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tui_renders() {
        let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 30)).unwrap();
        let a = App { cursor: 0, query: String::new(), searching: false, marked: Set::new(), installed_only: false };
        t.draw(|f| draw(f, &a, &Db::new(), 512, "Arch")).unwrap();
        let s: String = t.backend().buffer().content.iter().map(|c| c.symbol()).collect();
        assert!(s.contains("AeroDE Cleaner") && s.contains("kde") && s.contains("Under 1 GiB"));
    }
}
