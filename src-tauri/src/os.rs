//! Every difference between macOS and Windows lives here. Pure helpers take `win` so both sides stay testable on either machine.

use crate::system::process::Proc;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const WINDOWS: bool = cfg!(windows);
pub const LINUX: bool = cfg!(target_os = "linux");
/// Windows and Linux share the PC side of the UI: Ctrl shortcuts that leave Ctrl+letter to the shell,
/// Rume's own window controls and menus. Paths and shells still follow WINDOWS.
pub const PC: bool = !cfg!(target_os = "macos");
pub const MACHINE: &str = machine(PC);
pub const FILES: &str = if WINDOWS { "Explorer" } else if LINUX { "Files" } else { "Finder" };

pub const fn machine(win: bool) -> &'static str {
    if win { "PC" } else { "Mac" }
}

pub fn launch_hint(win: bool) -> &'static str {
    if win {
        "Open apps, files and links with: powershell.exe -NoProfile -Command \"Start-Process '<target>'\"."
    } else if LINUX {
        "Open apps, files and links with: xdg-open '<target>'."
    } else {
        "Launch Mac apps with open -a."
    }
}

pub fn no_git(win: bool) -> String {
    format!("git isn't on this {}", machine(win))
}

// Paths: Rume keeps every path with forward slashes, so one set of string rules serves both systems.

pub fn cursor_report(row: u16) -> String {
    format!("\x1b[{};1R", row + 1)
}

pub fn slash_on(win: bool, s: &str) -> String {
    if !win {
        return s.to_string();
    }
    let s = s.replace('\\', "/");
    let s = if s.len() > 3 && s.ends_with('/') { s.trim_end_matches('/').to_string() } else { s };
    let s = match s.strip_prefix("//?/") {
        Some(v) => v.strip_prefix("UNC/").map_or(v.to_string(), |unc| format!("//{unc}")),
        None => s,
    };
    let s = s.as_str();
    let b = s.as_bytes();
    let drive = |c: u8, rest: &str| format!("{}:{rest}", (c as char).to_ascii_uppercase());
    if b.len() >= 2 && b[0] == b'/' && b[1].is_ascii_alphabetic() && (b.len() == 2 || b[2] == b'/') {
        let rest = &s[2..];
        drive(b[1], if rest.is_empty() { "/" } else { rest })
    } else if b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic() {
        drive(b[0], &s[2..])
    } else {
        s.to_string()
    }
}

pub fn slash(s: &str) -> String {
    slash_on(WINDOWS, s)
}

pub trait Slash {
    fn slash(&self) -> String;
}

impl<P: AsRef<Path> + ?Sized> Slash for P {
    fn slash(&self) -> String {
        slash(&self.as_ref().to_string_lossy())
    }
}

pub fn is_abs(s: &str) -> bool {
    let b = s.as_bytes();
    s.starts_with('/') || s.starts_with('\\') || (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'/' | b'\\'))
}

pub fn base(s: &str) -> &str {
    s.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(s)
}

pub fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

pub fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace(['"', '\\', '$', '`'], ""))
}

pub fn sh_arg(s: &str) -> String {
    let plain = !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "._/-+@:%=,".contains(c));
    if plain { s.to_string() } else { crate::shell_words::shell_quote(s) }
}

// Action bar commands. Windows runs them from Git Bash too, so only steps with no Git Bash equivalent go through PowerShell.

fn ps(cmd: &str) -> String {
    format!("powershell.exe -NoProfile -Command {}", sh_arg(cmd))
}

pub fn open(win: bool, target: &str) -> String {
    if win { ps(&format!("Start-Process {}", ps_quote(target))) } else { format!("open {}", quoted(target)) }
}

pub fn open_app(win: bool, app: &str, arg: Option<&str>) -> String {
    if !win {
        return format!("open -a {}{}", quoted(app), arg.map(|a| format!(" {}", quoted(a))).unwrap_or_default());
    }
    let lnk = format!(
        "(Get-ChildItem \"$env:APPDATA\\Microsoft\\Windows\\Start Menu\",\"$env:ProgramData\\Microsoft\\Windows\\Start Menu\" -Recurse -Filter {} | Select-Object -First 1).FullName",
        ps_quote(&format!("{app}.lnk"))
    );
    ps(&format!("Start-Process {lnk}{}", arg.map(|a| format!(" -ArgumentList {}", ps_quote(a))).unwrap_or_default()))
}

pub fn quit_app(win: bool, app: &str) -> String {
    let app = app.replace(['"', '\\'], "");
    if win {
        ps(&format!("Get-Process | Where-Object {{ $_.Description -eq {0} -or $_.ProcessName -eq {0} }} | ForEach-Object {{ [void]$_.CloseMainWindow() }}", ps_quote(&app)))
    } else {
        format!("osascript -e {}", sh_arg(&format!("quit app \"{app}\"")))
    }
}

const PLAIN: &[(&str, &str, &str)] = &[
    ("project.finder", "open .", "powershell.exe -NoProfile -Command 'Start-Process .'"),
    ("sys.ip", "ipconfig getifaddr en0 || ipconfig getifaddr en1", "ipconfig.exe | grep IPv4"),
    ("sys.battery", "pmset -g batt", "powershell.exe -NoProfile -Command 'Get-CimInstance Win32_Battery | Select-Object EstimatedChargeRemaining,BatteryStatus'"),
    ("sys.processes", "top -l 1 -o cpu -n 10 -stats pid,command,cpu,mem", "powershell.exe -NoProfile -Command 'Get-Process | Sort-Object CPU -Descending | Select-Object -First 10 Id,ProcessName,CPU,WS'"),
    ("sys.ports", "lsof -nP -iTCP -sTCP:LISTEN", "netstat -ano | grep LISTENING"),
];

pub fn plain(win: bool, id: &str) -> &'static str {
    PLAIN.iter().find(|r| r.0 == id).map_or("", |r| if win { r.2 } else { r.1 })
}

pub fn port_who(win: bool, port: Option<u16>) -> String {
    match port {
        None => plain(win, "sys.ports").to_string(),
        Some(p) if win => format!("netstat -ano | grep LISTENING | grep ':{p} '"),
        Some(p) => format!("lsof -nP -iTCP:{p} -sTCP:LISTEN"),
    }
}

pub fn port_kill(win: bool, port: u16) -> String {
    if win {
        ps(&format!("Get-NetTCPConnection -State Listen -LocalPort {port} | ForEach-Object {{ Stop-Process -Id $_.OwningProcess -Force }}"))
    } else {
        format!("lsof -ti tcp:{port} -sTCP:LISTEN | xargs kill")
    }
}

pub fn zip(win: bool, to: &str) -> String {
    if win {
        let z = ps_quote(to);
        ps(&format!("Compress-Archive -Path (Get-ChildItem -Force -Exclude node_modules,.git) -DestinationPath {z} -Force; explorer.exe \"/select,$((Resolve-Path {z}).Path)\""))
    } else {
        let z = quoted(to);
        format!("zip -rq {z} . -x 'node_modules/*' '.git/*' && open -R {z}")
    }
}

// Programs.

pub fn command(bin: impl AsRef<OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(bin);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    c
}

pub fn own_group(c: &mut Command) -> &mut Command {
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(c, 0);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(c, 0x0800_0200);
    c
}

pub fn stop_tree(pid: u32) {
    let pid = pid.to_string();
    let _ = if WINDOWS { command("taskkill").args(["/T", "/F", "/PID", &pid]).status() } else { command("kill").args(["-TERM", &format!("-{pid}")]).status() };
}

pub fn exe_names_on(win: bool, name: &str) -> Vec<String> {
    if win { ["exe", "cmd", "bat"].iter().map(|e| format!("{name}.{e}")).collect() } else { vec![name.to_string()] }
}

pub fn exe_names(name: &str) -> Vec<String> {
    exe_names_on(WINDOWS, name)
}

pub fn runnable(p: &Path) -> bool {
    let Ok(m) = p.metadata() else { return false };
    #[cfg(unix)]
    return m.is_file() && std::os::unix::fs::PermissionsExt::mode(&m.permissions()) & 0o111 != 0;
    #[cfg(not(unix))]
    m.is_file()
}

pub fn file_key(p: &Path) -> Option<file_id::FileId> {
    file_id::get_file_id(p).ok()
}

// Shells.

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shell {
    Zsh,
    Bash,
    Pwsh,
    Other,
}

const ZSH_FILES: &[(&str, &str)] = &[
    (".zshenv", include_str!("../shell/zshenv")),
    (".zprofile", include_str!("../shell/zprofile")),
    (".zshrc", include_str!("../shell/zshrc")),
    ("rume.sh", include_str!("../shell/rume.sh")),
];
const BASH_FILES: &[(&str, &str)] = &[("bashrc", include_str!("../shell/bashrc")), ("rume.sh", include_str!("../shell/rume.sh"))];

impl Shell {
    pub fn label(path: &str) -> String {
        let name = base(path).to_lowercase();
        name.strip_suffix(".exe").unwrap_or(&name).to_string()
    }

    pub fn of(path: &str) -> Self {
        match Self::label(path).as_str() {
            "zsh" => Shell::Zsh,
            "bash" => Shell::Bash,
            "pwsh" | "powershell" => Shell::Pwsh,
            _ => Shell::Other,
        }
    }

    pub fn files(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Shell::Zsh => ZSH_FILES,
            Shell::Bash => BASH_FILES,
            _ => &[],
        }
    }

    pub fn args_on(self, win: bool, dir: Option<&Path>) -> Vec<String> {
        match (self, dir) {
            (Shell::Bash, Some(d)) => vec!["--rcfile".into(), d.join("bashrc").slash(), "-i".into()],
            (Shell::Pwsh, _) => vec!["-NoLogo".into()],
            (Shell::Other, _) if win => Vec::new(),
            _ => vec!["-l".into()],
        }
    }

    pub fn env_on(self, win: bool, dir: Option<&Path>) -> Vec<(&'static str, String)> {
        let mut env = Vec::new();
        if let (Shell::Zsh, Some(d)) = (self, dir) {
            env.push(("ZDOTDIR", d.slash()));
        }
        if self == Shell::Bash && win {
            env.extend([("CHERE_INVOKING", "1".to_string()), ("MSYSTEM", "MINGW64".to_string())]);
        }
        env
    }

    pub fn run_on(self, win: bool, cmd: &str) -> Vec<String> {
        match self {
            Shell::Pwsh => vec!["-NoProfile".into(), "-Command".into(), cmd.into()],
            Shell::Other if win => vec!["/C".into(), cmd.into()],
            _ => vec!["-lc".into(), cmd.into()],
        }
    }

    pub fn args(self, dir: Option<&Path>) -> Vec<String> {
        self.args_on(WINDOWS, dir)
    }

    pub fn env(self, dir: Option<&Path>) -> Vec<(&'static str, String)> {
        self.env_on(WINDOWS, dir)
    }

    pub fn run(self, cmd: &str) -> Vec<String> {
        self.run_on(WINDOWS, cmd)
    }
}

fn env_path(var: &str, rest: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(|v| PathBuf::from(v).join(rest))
}

pub fn shell() -> String {
    if let Some(s) = std::env::var("SHELL").ok().filter(|s| Path::new(s).is_file()) {
        return s;
    }
    if !WINDOWS {
        return "/bin/zsh".into();
    }
    git_candidates().iter().filter_map(|g| Some(g.parent()?.parent()?.join("bin/bash.exe")))
        .find(|p| p.is_file())
        .map(|p| p.slash())
        .unwrap_or_else(|| "powershell.exe".into())
}

// Where things are installed.

pub fn system_bins() -> Vec<PathBuf> {
    if WINDOWS {
        [("APPDATA", "npm"), ("LOCALAPPDATA", "Microsoft/WinGet/Links"), ("ProgramFiles", "Git/cmd"), ("LOCALAPPDATA", "Programs/Git/cmd")]
            .iter().filter_map(|(v, r)| env_path(v, r)).collect()
    } else {
        ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"].map(PathBuf::from).to_vec()
    }
}

pub fn git_candidates() -> Vec<PathBuf> {
    if WINDOWS {
        let installs = [("ProgramFiles", "Git/cmd/git.exe"), ("ProgramFiles(x86)", "Git/cmd/git.exe"), ("LOCALAPPDATA", "Programs/Git/cmd/git.exe")];
        let path = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).map(|d| d.join("git.exe")).collect::<Vec<_>>();
        installs.iter().filter_map(|(v, r)| env_path(v, r)).chain(path).collect()
    } else {
        // Linux distros put git in /usr/bin; on a Mac /usr/bin/git is Apple's stub that pops an install dialog, so it stays off that list.
        let linux: &[&str] = if LINUX { &["/usr/bin/git"] } else { &[] };
        ["/opt/homebrew/bin/git", "/usr/local/bin/git", "/Library/Developer/CommandLineTools/usr/bin/git", "/Applications/Xcode.app/Contents/Developer/usr/bin/git"]
            .iter().chain(linux).map(PathBuf::from).collect()
    }
}

pub fn apps() -> Vec<String> {
    let (roots, ext, depth): (Vec<PathBuf>, &str, usize) = if WINDOWS {
        (["APPDATA", "ProgramData"].iter().filter_map(|v| env_path(v, "Microsoft/Windows/Start Menu")).collect(), ".lnk", 2)
    } else {
        let home = dirs::home_dir().unwrap_or_default().join("Applications");
        (["/Applications", "/Applications/Utilities", "/System/Applications", "/System/Applications/Utilities"].map(PathBuf::from).into_iter().chain([home]).collect(), ".app", 0)
    };
    let mut out = Vec::new();
    let mut stack: Vec<(PathBuf, usize)> = roots.into_iter().map(|r| (r, 0)).collect();
    while let Some((dir, n)) = stack.pop() {
        for e in crate::paths::dir_entries(&dir) {
            let name = e.file_name().to_string_lossy().into_owned();
            match name.strip_suffix(ext) {
                Some(app) => out.push(app.to_string()),
                None if n < depth && e.path().is_dir() => stack.push((e.path(), n + 1)),
                None => {}
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

// Running processes, the same way on both systems.

pub fn own_cmd(parts: &[String]) -> String {
    let mut parts: Vec<String> = parts.iter().map(|p| slash(p)).collect();
    if let Some(first) = parts.first_mut() {
        if let Some(stem) = first.strip_suffix(".exe").or_else(|| first.strip_suffix(".EXE")) {
            *first = stem.to_string();
        }
        if first.contains(char::is_whitespace) {
            *first = base(first).to_string();
        }
    }
    parts.join(" ")
}

// Git Bash starts a program through a process that exits, so Windows loses the program's parent; its own ps keeps it.
pub fn msys_parents(ps: &str) -> HashMap<u32, u32> {
    let rows: Vec<(u32, u32, u32)> = ps.lines().filter_map(|l| {
        let mut it = l.trim_start_matches(|c: char| c.is_ascii_alphabetic() || c == ' ').split_whitespace();
        Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?, { it.next()?; it.next()?.parse().ok()? }))
    }).collect();
    let win: HashMap<u32, u32> = rows.iter().map(|&(pid, _, w)| (pid, w)).collect();
    rows.iter().filter_map(|&(_, ppid, w)| Some((w, *win.get(&ppid)?))).collect()
}

pub fn procs() -> Vec<Proc> {
    // macOS keeps ps: it also gives each process its terminal's foreground group, which tells what runs in front of a tab
    #[cfg(unix)]
    if !WINDOWS {
        return crate::system::process::parse_ps(&crate::system::process::stdout(&["ps", "-axww", "-o", "pid=,ppid=,tpgid=,etime=,command="]));
    }
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    // Rume asks every second. One table kept between calls, and a process's command line read once, not on every call:
    // reading every command line again each time costs real CPU on Windows.
    static SYS: std::sync::LazyLock<std::sync::Mutex<Option<System>>> = std::sync::LazyLock::new(|| std::sync::Mutex::new(System::new().ok()));
    let mut guard = SYS.lock().unwrap();
    let Some(sys) = guard.as_mut() else { return Vec::new() };
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_cmd(UpdateKind::OnlyIfNotSet));
    // ponytail: runs Git's ps on every refresh; read it only when a tab runs something if that costs too much
    static PS: std::sync::LazyLock<Option<String>> = std::sync::LazyLock::new(|| {
        Path::new(&shell()).ancestors().map(|a| a.join("usr/bin/ps.exe")).find(|p| p.is_file()).map(|p| p.to_string_lossy().into_owned())
    });
    let fixed = PS.as_deref().map_or_else(HashMap::new, |ps| msys_parents(&crate::system::process::stdout(&[ps, "-W"])));
    sys.processes().values().filter_map(|p| {
        let args: Vec<String> = p.cmd().iter().map(|a| a.to_string_lossy().into_owned()).collect();
        let args = if args.is_empty() { vec![p.name().to_string_lossy().into_owned()] } else { args };
        let pid = p.pid().as_u32();
        Some(Proc { pid, ppid: fixed.get(&pid).copied().or(p.parent().map(|x| x.as_u32()))?, tpgid: 0, secs: p.run_time(), cmd: own_cmd(&args) })
    }).collect()
}

/// Whether a terminal's shell waits at its prompt rather than running a command.
pub fn at_prompt(master: &dyn portable_pty::MasterPty, shell: u32) -> bool {
    #[cfg(unix)]
    {
        master.process_group_leader() == Some(shell as i32)
    }
    #[cfg(windows)]
    {
        // no terminal process groups: the shell is at its prompt when nothing runs under it.
        // Listing every process takes a while on Windows, so a list up to 1.5 s old is used.
        let _ = master;
        !crate::agents::tabs::procs_within(std::time::Duration::from_millis(1500)).iter().any(|p| p.ppid == shell)
    }
}

pub fn cwd_of(pids: &[u32]) -> HashMap<u32, String> {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let Ok(mut sys) = System::new() else { return HashMap::new() };
    let want: Vec<Pid> = pids.iter().map(|p| Pid::from_u32(*p)).collect();
    sys.refresh_processes_specifics(ProcessesToUpdate::Some(&want), true, ProcessRefreshKind::nothing().with_cwd(UpdateKind::Always));
    sys.processes().values().filter_map(|p| Some((p.pid().as_u32(), p.cwd()?.slash()))).collect()
}

pub fn listening() -> HashMap<u32, Vec<u16>> {
    ports_by_pid(listeners::get_all().into_iter().flatten().filter(|l| l.protocol == listeners::Protocol::TCP && l.state == listeners::SocketState::Listen).map(|l| (l.process.pid, l.socket.port())))
}

fn ports_by_pid(open: impl IntoIterator<Item = (u32, u16)>) -> HashMap<u32, Vec<u16>> {
    let mut out: HashMap<u32, Vec<u16>> = HashMap::new();
    for (pid, port) in open {
        out.entry(pid).or_default().push(port);
    }
    for ports in out.values_mut() {
        ports.sort();
        ports.dedup();
    }
    out
}

// Desktop services.

const MAC_COPY_IMAGE: &str = r#"use framework "AppKit"
on run argv
  set img to current application's NSImage's alloc()'s initWithContentsOfFile:(item 1 of argv)
  if img is missing value then error "not an image"
  set pb to current application's NSPasteboard's generalPasteboard()
  pb's clearContents()
  pb's writeObjects:{img}
end run"#;

pub fn copy_image_cmd(win: bool, path: &str) -> (String, Vec<String>) {
    if win {
        let script = format!("Add-Type -AssemblyName System.Windows.Forms,System.Drawing; [System.Windows.Forms.Clipboard]::SetImage([System.Drawing.Image]::FromFile({}))", ps_quote(path));
        ("powershell.exe".into(), vec!["-NoProfile".into(), "-STA".into(), "-Command".into(), script])
    } else {
        ("/usr/bin/osascript".into(), vec!["-e".into(), MAC_COPY_IMAGE.into(), path.into()])
    }
}

pub fn copy_image(path: &str) -> Result<(), String> {
    let (bin, args) = copy_image_cmd(WINDOWS, path);
    let out = command(bin).args(args).output().map_err(|e| e.to_string())?;
    crate::system::process::stdout_or_stderr(out).map(drop)
}

pub fn install_git() -> Result<(), String> {
    if WINDOWS {
        command("cmd").args(["/C", "start", "", "winget", "install", "--id", "Git.Git", "-e", "--source", "winget"]).status().map_err(|e| e.to_string())?;
        return Ok(());
    }
    if LINUX {
        return Err("Install git from a terminal: sudo dnf install git (Fedora) or sudo apt install git (Ubuntu)".into());
    }
    command("/usr/bin/xcode-select").arg("--install").status().map_err(|e| e.to_string())?;
    std::thread::spawn(|| {
        for _ in 0..20 {
            std::thread::sleep(std::time::Duration::from_millis(250));
            if command("pgrep").args(["-f", "Install Command Line Developer Tools"]).output().is_ok_and(|o| o.status.success()) {
                let _ = command("open").arg("/System/Library/CoreServices/Install Command Line Developer Tools.app").status();
                return;
            }
        }
    });
    Ok(())
}

// Window.

pub const MENU_BAR: bool = !PC;
pub const OWN_CONTROLS: bool = PC;
pub const GIT_HELP: (&str, &str) = if WINDOWS {
    ("Git for Windows installs through winget", "Install Git")
} else if LINUX {
    ("Your package manager has it", "Show how")
} else {
    ("Apple's free developer tools add it", "Install developer tools")
};


pub fn main_window(app: &tauri::App) -> tauri::Result<()> {
    #[cfg(target_os = "macos")]
    use tauri::window::{Effect, EffectState, EffectsBuilder};
    let w = tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::default())
        .title("Rume")
        .inner_size(1320.0, 840.0)
        .min_inner_size(900.0, 560.0)
        // Linux has no blur behind windows, and WebKitGTK on Wayland repaints a transparent window only where it changes,
        // so most of Rume never shows. Linux gets a solid window.
        .transparent(!LINUX)
        .disable_drag_drop_handler();
    #[cfg(target_os = "macos")]
    let w = w.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true)
        .effects(EffectsBuilder::new().effect(Effect::UnderWindowBackground).state(EffectState::Active).build());
    // Acrylic, Windows 11's own frosted glass, set once: reapplying a backdrop re-lays out the frameless window.
    // See-through is the page's own opacity over it, and at 0 the page covers it.
    #[cfg(windows)]
    let w = w.decorations(false).browser_accelerator_keys(false).effects(
        tauri::window::EffectsBuilder::new().effect(tauri::window::Effect::Acrylic).state(tauri::window::EffectState::Active).build(),
    );
    // Linux: Rume draws its own title bar and window buttons (as on Windows) instead of the desktop's frame plus a menu bar.
    #[cfg(target_os = "linux")]
    let w = w.decorations(false);
    let _w = w.build()?;
    #[cfg(windows)]
    {
        hear_drops(&_w);
        keep_backdrop_lit(&_w);
    }
    Ok(())
}

// Windows dims Acrylic to a flat colour when the window is told it lost focus; telling it it is still lit keeps the glass.
#[cfg(windows)]
fn keep_backdrop_lit(w: &tauri::WebviewWindow) {
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::WM_NCACTIVATE;
    unsafe extern "system" fn lit(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
        unsafe { DefSubclassProc(h, msg, if msg == WM_NCACTIVATE { WPARAM(1) } else { wp }, lp) }
    }
    if let Ok(h) = w.hwnd() {
        unsafe { let _ = SetWindowSubclass(HWND(h.0), Some(lit), 1, 0); }
    }
}

#[cfg_attr(not(target_os = "macos"), allow(unused_variables))]
pub fn look_up(window: &tauri::WebviewWindow, word: String, x: f64, y: f64, font: String, size: f64) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let view = window.ns_view().map_err(|e| e.to_string())? as usize;
        window.run_on_main_thread(move || unsafe {
            use objc2::{msg_send, runtime::AnyObject, AnyThread};
            use objc2_app_kit::{NSFont, NSFontAttributeName};
            use objc2_foundation::{NSAttributedString, NSDictionary, NSPoint, NSRect, NSString};
            let view = view as *mut AnyObject;
            let bounds: NSRect = msg_send![view, bounds];
            let flipped: bool = msg_send![view, isFlipped];
            let at = NSPoint::new(x, if flipped { y } else { bounds.size.height - y });
            let face = NSFont::fontWithName_size(&NSString::from_str(&font), size).or_else(|| NSFont::userFixedPitchFontOfSize(size));
            let attrs = face.map(|f| NSDictionary::from_slices(&[NSFontAttributeName], &[&*f as &AnyObject]));
            let text = NSAttributedString::initWithString_attributes(NSAttributedString::alloc(), &NSString::from_str(&word), attrs.as_deref());
            let _: () = msg_send![view, showDefinitionForAttributedString: &*text, atPoint: at];
        }).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Paths of files dropped from Explorer. The page hands WebView2 the dropped File objects, which carry their real paths.
#[cfg(windows)]
pub static DROPPED: std::sync::Mutex<Option<Vec<String>>> = std::sync::Mutex::new(None);

#[cfg(windows)]
pub fn hear_drops(w: &tauri::WebviewWindow) {
    let _ = w.with_webview(|wv| unsafe {
        use webview2_com::{take_pwstr, Microsoft::Web::WebView2::Win32::*, WebMessageReceivedEventHandler};
        use windows_core::{Interface, PWSTR};
        let Ok(core) = wv.controller().CoreWebView2() else { return };
        let handler = WebMessageReceivedEventHandler::create(Box::new(|_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut msg = PWSTR::null();
            if args.TryGetWebMessageAsString(&mut msg).is_err() || take_pwstr(msg) != DROP_MESSAGE {
                return Ok(());
            }
            let list = args.cast::<ICoreWebView2WebMessageReceivedEventArgs2>()?.AdditionalObjects()?;
            let mut n = 0;
            list.Count(&mut n)?;
            let paths = (0..n).filter_map(|i| {
                let file = list.GetValueAtIndex(i).ok()?.cast::<ICoreWebView2File>().ok()?;
                let mut p = PWSTR::null();
                file.Path(&mut p).ok()?;
                Some(slash(&take_pwstr(p)))
            }).collect();
            *DROPPED.lock().unwrap() = Some(paths);
            Ok(())
        }));
        let _ = core.add_WebMessageReceived(&handler, &mut 0);
    });
}

#[cfg_attr(not(windows), allow(dead_code))]
pub const DROP_MESSAGE: &str = "rume-drop";

// Keys: one table drives the Mac menu, the Windows key handler and every shortcut label in the UI.

pub const KEYS: &[(&str, &str, &str)] = &[
    ("settings", "Settings…", "CmdOrCtrl+,"),
    ("quit", "Quit Rume", "CmdOrCtrl+Q"),
    ("new_tab", "New Tab", "CmdOrCtrl+T"),
    ("browse", "Open Project…", "CmdOrCtrl+O"),
    ("open_folder", "Open Folder…", "CmdOrCtrl+Shift+O"),
    ("reveal", if WINDOWS { "Show Folder in Explorer" } else { "Show Folder in Finder" }, "CmdOrCtrl+Alt+R"),
    ("hide_folder", "Remove Folder from Sidebar", "CmdOrCtrl+Alt+Backspace"),
    ("close_tab", "Close Tab", "CmdOrCtrl+W"),
    ("interrupt", "Send Interrupt", "CmdOrCtrl+."),
    ("copy", "Copy", "CmdOrCtrl+C"),
    ("paste", "Paste", "CmdOrCtrl+V"),
    ("select_all", "Select All", "CmdOrCtrl+A"),
    ("find", "Find…", "CmdOrCtrl+F"),
    ("find_sel", "Use Selection for Find", "CmdOrCtrl+E"),
    ("keep", "Keep Selection in Log", "CmdOrCtrl+L"),
    ("clear", "Clear Scrollback", "CmdOrCtrl+Alt+K"),
    ("search", "Search Everything…", "CmdOrCtrl+K"),
    ("suggest", "Suggest Commands", "CmdOrCtrl+J"),
    ("toggle_nav", "Show or Hide Folders", "CmdOrCtrl+B"),
    ("toggle_aside", "Show or Hide Log", "CmdOrCtrl+Alt+B"),
    ("bigger", "Bigger", "CmdOrCtrl+="),
    ("smaller", "Smaller", "CmdOrCtrl+-"),
    ("actual", "Actual Size", "CmdOrCtrl+0"),
    ("top", "Scroll to Top", "CmdOrCtrl+Home"),
    ("bottom", "Scroll to Bottom", "CmdOrCtrl+End"),
    ("page_up", "Page Up", "CmdOrCtrl+PageUp"),
    ("page_down", "Page Down", "CmdOrCtrl+PageDown"),
    ("next_tab", "Show Next Tab", "CmdOrCtrl+Shift+]"),
    ("prev_tab", "Show Previous Tab", "CmdOrCtrl+Shift+["),
    ("prev_folder", "Previous Folder", "CmdOrCtrl+Up"),
    ("next_folder", "Next Folder", "CmdOrCtrl+Down"),
];

// On Windows, Ctrl plus a letter belongs to the shell (Ctrl+C, Ctrl+W, Ctrl+L), so app shortcuts take Ctrl+Shift like Windows Terminal.
pub fn accel_on(win: bool, accel: &str) -> String {
    if !win {
        return accel.to_string();
    }
    let parts: Vec<&str> = accel.split('+').collect();
    let key = parts.last().copied().unwrap_or("");
    let has = |m: &str| parts.contains(&m);
    let letter = key.len() == 1 && key.chars().all(|c| c.is_ascii_alphabetic() || "[]\\".contains(c));
    let mut mods = vec!["Ctrl"];
    if has("Shift") || has("Alt") || letter {
        mods.push("Shift");
    }
    if has("Alt") || (has("Shift") && letter) {
        mods.push("Alt");
    }
    format!("{}+{key}", mods.join("+"))
}

// Shortcuts that keep plain Ctrl plus their letter on a PC, giving up that key in the shell.
const WIN_PLAIN: &[&str] = &["search", "new_tab", "close_tab", "copy", "paste", "quit"];

pub fn keys_on(win: bool) -> Vec<(String, String, String)> {
    let tabs = (1..=9).map(|n| (format!("tab_{n}"), format!("Tab {n}"), format!("CmdOrCtrl+{n}")));
    KEYS.iter().map(|(i, l, a)| (i.to_string(), l.to_string(), a.to_string())).chain(tabs)
        .map(|(i, l, a)| {
            let a = if win && WIN_PLAIN.contains(&i.as_str()) { a.replace("CmdOrCtrl", "Ctrl") } else { accel_on(win, &a) };
            (i, l, a)
        })
        .collect()
}

pub fn keys() -> Vec<(String, String, String)> {
    keys_on(PC)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listening_ports_group_by_process_sorted_once_each() {
        let got = ports_by_pid([(7, 5173), (7, 3000), (9, 80), (7, 5173)]);
        assert_eq!(got, HashMap::from([(7, vec![3000, 5173]), (9, vec![80])]));
    }

    #[test]
    fn windows_paths_become_forward_slashed_with_a_capital_drive() {
        assert_eq!(slash_on(true, r"c:\Users\me\proj"), "C:/Users/me/proj");
        assert_eq!(slash_on(true, r"\\?\C:\Users\me"), "C:/Users/me");
        assert_eq!(slash_on(true, r"\\?\c:\Users\me"), "C:/Users/me");
        assert_eq!(slash_on(true, r"\\?\UNC\server\share\dir"), "//server/share/dir");
        assert_eq!(slash_on(true, r"\\server\share"), "//server/share");
        assert_eq!(slash_on(true, "/c/Users/me/a.png"), "C:/Users/me/a.png");
        assert_eq!(slash_on(true, "/d"), "D:/");
        assert_eq!(slash_on(true, "/tmp/x"), "/tmp/x");
        assert_eq!(slash_on(true, r"C:\Users\me\proj\"), "C:/Users/me/proj");
        assert_eq!(slash_on(true, r"C:\"), "C:/");
        assert_eq!(slash_on(false, r"a\b"), r"a\b");
    }

    #[test]
    fn absolute_and_base_read_both_separators() {
        for p in ["/u/a", "C:/a", r"C:\a", r"\\server\share"] {
            assert!(is_abs(p), "{p}");
        }
        assert!(!is_abs("a/b") && !is_abs("~/a") && !is_abs("C:"));
        assert_eq!(base(r"C:\Users\me\proj\"), "proj");
        assert_eq!(base("/u/me/proj"), "proj");
    }

    #[test]
    fn windows_finds_exe_and_npm_shims_not_bare_scripts() {
        assert_eq!(exe_names_on(true, "acme"), ["acme.exe", "acme.cmd", "acme.bat"]);
        assert_eq!(exe_names_on(false, "acme"), ["acme"]);
    }

    #[test]
    fn each_shell_starts_with_rume_files_and_runs_one_command() {
        let d = Path::new("/data/shell");
        assert_eq!(Shell::of(r"C:\Program Files\Git\bin\bash.exe"), Shell::Bash);
        assert_eq!(Shell::of("/bin/zsh"), Shell::Zsh);
        assert_eq!(Shell::of("pwsh.exe"), Shell::Pwsh);
        assert_eq!(Shell::Bash.args_on(true, Some(d)), ["--rcfile", "/data/shell/bashrc", "-i"]);
        assert_eq!(Shell::Bash.args_on(false, None), ["-l"]);
        assert_eq!(Shell::Zsh.env_on(false, Some(d)), [("ZDOTDIR", "/data/shell".to_string())]);
        assert!(Shell::Bash.env_on(true, None).contains(&("CHERE_INVOKING", "1".to_string())));
        assert_eq!(Shell::Other.args_on(true, None), Vec::<String>::new());
        assert_eq!(Shell::Bash.run_on(true, "ls"), ["-lc", "ls"]);
        assert_eq!(Shell::Pwsh.run_on(true, "ls"), ["-NoProfile", "-Command", "ls"]);
        assert_eq!(Shell::Other.run_on(true, "dir"), ["/C", "dir"]);
    }

    #[test]
    fn commands_read_with_forward_slashes_and_no_exe() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        if WINDOWS {
            assert_eq!(own_cmd(&s(&[r"C:\nodejs\node.exe", r"C:\Users\me\AppData\Roaming\npm\node_modules\acme\cli.js", "-c"])), "C:/nodejs/node C:/Users/me/AppData/Roaming/npm/node_modules/acme/cli.js -c");
        }
        assert_eq!(own_cmd(&s(&["node", "server.js"])), "node server.js");
    }

    #[test]
    fn a_program_installed_under_a_folder_with_spaces_is_named_for_itself() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let cmd = own_cmd(&s(&["/Apps Folder/Tools/bin/bash.exe", "--rcfile", "x"]));
        assert_eq!(crate::terminal::tasks::prog(&cmd), "bash");
        assert_eq!(crate::terminal::tasks::prog(&own_cmd(&s(&["/Apps Folder/node/node", "/home/me/cli.js"]))), "cli.js");
    }

    #[test]
    fn windows_shortcuts_leave_ctrl_letters_to_the_shell() {
        assert_eq!(accel_on(true, "CmdOrCtrl+K"), "Ctrl+Shift+K");
        assert_eq!(accel_on(true, "CmdOrCtrl+Shift+O"), "Ctrl+Shift+Alt+O");
        assert_eq!(accel_on(true, "CmdOrCtrl+Alt+B"), "Ctrl+Shift+Alt+B");
        assert_eq!(accel_on(true, "CmdOrCtrl+Shift+]"), "Ctrl+Shift+Alt+]");
        assert_eq!(accel_on(true, "CmdOrCtrl+,"), "Ctrl+,");
        assert_eq!(accel_on(true, "CmdOrCtrl+Up"), "Ctrl+Up");
        assert_eq!(accel_on(true, "CmdOrCtrl+1"), "Ctrl+1");
        assert_eq!(accel_on(false, "CmdOrCtrl+K"), "CmdOrCtrl+K");
        let all: Vec<String> = keys_on(true).into_iter().map(|k| k.2).collect();
        let unique: std::collections::HashSet<&String> = all.iter().collect();
        assert_eq!(unique.len(), all.len(), "two shortcuts collide on Windows");
    }

    #[test]
    fn palette_and_tabs_keep_plain_ctrl_on_windows() {
        let accel = |win: bool, id: &str| keys_on(win).into_iter().find(|k| k.0 == id).unwrap().2;
        assert_eq!(accel(true, "search"), "Ctrl+K");
        assert_eq!(accel(true, "new_tab"), "Ctrl+T");
        assert_eq!(accel(true, "close_tab"), "Ctrl+W");
        assert_eq!(accel(true, "find"), "Ctrl+Shift+F");
        assert_eq!(accel(false, "search"), "CmdOrCtrl+K");
    }

    #[test]
    fn git_bash_tells_the_windows_parent_of_a_program_started_from_its_shell() {
        let ps = "      PID    PPID    PGID     WINPID   TTY         UID    STIME COMMAND
  4204748       0       0      10444  ?              0 07:04:03 C:\\Program Files\\Git\\bin\\bash.exe
     1243       1    1243      10464  cons5     197608 07:04:03 /usr/bin/bash
     1259    1243    1259       1544  cons5     197608 07:04:06 /c/Program Files/nodejs/node
I    1260    1259    1259       2000  cons5     197608 07:04:06 /usr/bin/sh";
        let p = msys_parents(ps);
        assert_eq!(p.get(&1544), Some(&10464));
        assert_eq!(p.get(&2000), Some(&1544));
        assert_eq!(p.get(&10464), None);
    }

    #[test]
    fn a_shell_started_below_a_replayed_screen_is_told_the_row_it_starts_on() {
        assert_eq!(cursor_report(0), "\x1b[1;1R");
        assert_eq!(cursor_report(12), "\x1b[13;1R");
    }

    #[test]
    fn copy_and_paste_keep_plain_ctrl_on_windows() {
        let accel = |win: bool, id: &str| keys_on(win).into_iter().find(|k| k.0 == id).unwrap().2;
        assert_eq!(accel(true, "copy"), "Ctrl+C");
        assert_eq!(accel(true, "paste"), "Ctrl+V");
        assert_eq!(accel(false, "copy"), "CmdOrCtrl+C");
    }

    #[test]
    fn ctrl_q_quits_on_windows() {
        let accel = |win: bool| keys_on(win).into_iter().find(|k| k.0 == "quit").unwrap().2;
        assert_eq!(accel(true), "Ctrl+Q");
        assert_eq!(accel(false), "CmdOrCtrl+Q");
    }

    #[test]
    fn windows_copies_images_with_powershell() {
        let (bin, args) = copy_image_cmd(true, "C:/Users/o'neil/a.png");
        assert_eq!(bin, "powershell.exe");
        assert!(args.last().unwrap().ends_with("FromFile('C:/Users/o''neil/a.png'))"));
    }

    #[test]
    fn running_processes_include_this_test() {
        let me = std::process::id();
        assert!(procs().iter().any(|p| p.pid == me));
    }
}
