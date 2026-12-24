use anyhow::{Context, Result, bail};
use chrono::Local;
use clap::{Parser, Subcommand};
use colored::Colorize;
use indicatif::{MultiProgress, ProgressBar, ProgressStyle};
use rayon::prelude::*;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

// ── CLI definition ────────────────────────────────────────────────────────────

#[derive(Parser)]
#[command(
    name = "adblock",
    about = "System-wide ad blocker — blocks ads in every app on your PC",
    version = "1.0.1",
    long_about = None
)]
struct Cli {
    #[arg(long, hide = true)]
    elevated: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Download blocklists and enable ad blocking
    Enable,
    /// Remove ad blocking and restore original hosts file
    Disable,
    /// Re-download blocklists and refresh blocked domains
    Update,
    /// Show current blocking status and stats
    Status,
}

impl Command {
    fn requires_admin(&self) -> bool {
        matches!(self, Self::Enable | Self::Disable | Self::Update)
    }

    #[cfg(windows)]
    fn as_arg(&self) -> &'static str {
        match self {
            Self::Enable => "enable",
            Self::Disable => "disable",
            Self::Update => "update",
            Self::Status => "status",
        }
    }
}

// ── Blocklist sources ─────────────────────────────────────────────────────────

const BLOCKLISTS: &[(&str, &str)] = &[
    (
        "Steven Black (unified)",
        "https://raw.githubusercontent.com/StevenBlack/hosts/master/hosts",
    ),
    (
        "AdGuard DNS",
        "https://adguardteam.github.io/AdGuardSDNSFilter/Filters/filter.txt",
    ),
    (
        "EasyList (domains)",
        "https://raw.githubusercontent.com/nicholasstephan/easylist/master/easylist_adservers.txt",
    ),
    (
        "Malware domains",
        "https://malware-filter.gitlab.io/malware-filter/urlhaus-filter-hosts.txt",
    ),
    (
        "AdAway",
        "https://adaway.org/hosts.txt",
    ),
];

// ── Paths ─────────────────────────────────────────────────────────────────────

fn hosts_path() -> PathBuf {
    PathBuf::from(r"C:\Windows\System32\drivers\etc\hosts")
}

fn backup_path() -> PathBuf {
    PathBuf::from(r"C:\Windows\System32\drivers\etc\hosts.adblock.bak")
}

// ── Markers written into the hosts file ───────────────────────────────────────

const BLOCK_START: &str = "# ===== ADBLOCK START =====";
const BLOCK_END: &str = "# ===== ADBLOCK END =====";

// ── Entry point ───────────────────────────────────────────────────────────────

fn main() {
    let cli = Cli::parse();

    if !cli.elevated && cli.command.requires_admin() {
        match request_elevation(&cli.command) {
            Ok(true) => return,
            Ok(false) => {}
            Err(e) => {
                eprintln!("{} {}", "error:".red().bold(), e);
                std::process::exit(1);
            }
        }
    }

    let result = match cli.command {
        Command::Enable => cmd_enable(),
        Command::Disable => cmd_disable(),
        Command::Update => cmd_update(),
        Command::Status => cmd_status(),
    };

    if let Err(e) = result {
        eprintln!("{} {}", "error:".red().bold(), e);
        // Suggest elevation if likely a permission problem
        if e.to_string().to_lowercase().contains("access") 
            || e.to_string().to_lowercase().contains("permission")
            || e.to_string().to_lowercase().contains("denied")
        {
            eprintln!(
                "\n{} Run this program as Administrator (right-click → Run as administrator).",
                "hint:".yellow().bold()
            );
        }
        std::process::exit(1);
    }
}

// ── Commands ──────────────────────────────────────────────────────────────────

fn cmd_enable() -> Result<()> {
    check_admin()?;

    if is_enabled() {
        println!("{} Ad blocking is already enabled. Use {} to refresh.", 
            "info:".cyan().bold(), "`adblock update`".bold());
        return Ok(());
    }

    println!("{}", "Enabling ad blocking…".bold());
    let domains = fetch_all_domains()?;
    apply_blocklist(&domains)?;
    println!(
        "\n{} Ad blocking enabled — {} domains blocked.",
        "✓".green().bold(),
        format_num(domains.len())
    );
    flush_dns();
    Ok(())
}

fn cmd_disable() -> Result<()> {
    check_admin()?;

    if !is_enabled() {
        println!("{} Ad blocking is not currently enabled.", "info:".cyan().bold());
        return Ok(());
    }

    remove_blocklist()?;
    println!("{} Ad blocking disabled. Your hosts file has been restored.", "✓".green().bold());
    flush_dns();
    Ok(())
}

fn cmd_update() -> Result<()> {
    check_admin()?;

    println!("{}", "Updating blocklists…".bold());
    let domains = fetch_all_domains()?;

    // Remove old block, re-apply fresh
    let hosts = read_hosts()?;
    let clean = strip_adblock_section(&hosts);
    let updated = append_adblock_section(&clean, &domains);
    write_hosts(&updated)?;

    println!(
        "\n{} Blocklist updated — {} domains blocked.",
        "✓".green().bold(),
        format_num(domains.len())
    );
    flush_dns();
    Ok(())
}

fn cmd_status() -> Result<()> {
    let hosts = read_hosts()?;

    if !hosts.contains(BLOCK_START) {
        println!("{} Ad blocking is {}", "status:".cyan().bold(), "DISABLED".red().bold());
        return Ok(());
    }

    let count = hosts
        .lines()
        .filter(|l| {
            let l = l.trim();
            (l.starts_with("0.0.0.0") || l.starts_with("127.0.0.1"))
                && !l.contains("localhost")
                && !l.contains("broadcasthost")
                && l.split_whitespace().count() >= 2
        })
        .count();

    println!("{} Ad blocking is {}", "status:".cyan().bold(), "ENABLED".green().bold());
    println!("  {} domains blocked", format_num(count).bold());

    if backup_path().exists() {
        println!("  Backup stored at {}", backup_path().display());
    }
    Ok(())
}

// ── Fetching ──────────────────────────────────────────────────────────────────

fn fetch_all_domains() -> Result<HashSet<String>> {
    let mp = MultiProgress::new();
    let style = ProgressStyle::with_template(
        "  {spinner:.cyan} {msg:<45} {pos:>6} domains"
    )
    .unwrap()
    .tick_strings(&["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏", "✓"]);

    // Collect progress bars first (must be on same thread as MultiProgress)
    let bars: Vec<ProgressBar> = BLOCKLISTS
        .iter()
        .map(|(name, _)| {
            let pb = mp.add(ProgressBar::new_spinner());
            pb.set_style(style.clone());
            pb.set_message(name.to_string());
            pb.enable_steady_tick(std::time::Duration::from_millis(80));
            pb
        })
        .collect();

    // Fetch in parallel
    let results: Vec<HashSet<String>> = BLOCKLISTS
        .par_iter()
        .zip(bars.par_iter())
        .map(|((_, url), pb)| {
            let domains = fetch_domains(url).unwrap_or_default();
            pb.set_position(domains.len() as u64);
            pb.finish();
            domains
        })
        .collect();

    // Merge all sets
    let mut all: HashSet<String> = HashSet::new();
    for set in results {
        all.extend(set);
    }

    println!(
        "\n  {} Fetched {} unique domains from {} sources",
        "→".cyan(),
        format_num(all.len()).bold(),
        BLOCKLISTS.len()
    );
    Ok(all)
}

fn fetch_domains(url: &str) -> Result<HashSet<String>> {
    let body = minreq::get(url)
        .with_timeout(30)
        .with_header("User-Agent", "adblock-cli/1.0")
        .send()?
        .as_str()?
        .to_owned();
    Ok(parse_hosts_or_list(&body))
}

/// Parse both hosts-file format and plain domain list format.
fn parse_hosts_or_list(text: &str) -> HashSet<String> {
    let mut set = HashSet::new();
    for line in text.lines() {
        let line = line.trim();
        // Skip comments and empty lines
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            continue;
        }
        // Hosts-file format: "0.0.0.0 ads.example.com" or "127.0.0.1 ads.example.com"
        if line.starts_with("0.0.0.0") || line.starts_with("127.0.0.1") {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if let Some(domain) = parts.get(1) {
                let d = domain.to_lowercase();
                if is_valid_domain(&d) && !is_local(&d) {
                    set.insert(d);
                }
            }
        } else {
            // Plain domain list (AdGuard / EasyList domain format)
            // Strip leading "||" and trailing "^" used in AdGuard syntax
            let d = line
                .trim_start_matches("||")
                .trim_end_matches('^')
                .trim_end_matches('/')
                .to_lowercase();
            if is_valid_domain(&d) && !is_local(&d) {
                set.insert(d);
            }
        }
    }
    set
}

fn is_valid_domain(d: &str) -> bool {
    !d.is_empty()
        && d.contains('.')
        && !d.contains('/')
        && !d.contains(' ')
        && !d.starts_with('.')
        && d.len() <= 253
}

fn is_local(d: &str) -> bool {
    matches!(
        d,
        "localhost"
            | "localhost.localdomain"
            | "local"
            | "broadcasthost"
            | "ip6-localhost"
            | "ip6-loopback"
    ) || d.ends_with(".local")
        || d.ends_with(".internal")
}

// ── Hosts file manipulation ───────────────────────────────────────────────────

fn read_hosts() -> Result<String> {
    fs::read_to_string(hosts_path()).context("Failed to read hosts file")
}

fn write_hosts(content: &str) -> Result<()> {
    fs::write(hosts_path(), content).context(
        "Windows denied access to the hosts file. Approve the Administrator prompt and try again.",
    )
}

fn backup_hosts(content: &str) -> Result<()> {
    if !backup_path().exists() {
        fs::write(backup_path(), content).context("Failed to create backup")?;
    }
    Ok(())
}

fn apply_blocklist(domains: &HashSet<String>) -> Result<()> {
    let current = read_hosts()?;
    backup_hosts(&current)?;
    let clean = strip_adblock_section(&current);
    let updated = append_adblock_section(&clean, domains);
    write_hosts(&updated)
}

fn remove_blocklist() -> Result<()> {
    let current = read_hosts()?;
    let clean = strip_adblock_section(&current);
    write_hosts(&clean)?;

    // Restore from backup if original was backed up and now hosts is minimal
    // (we keep the backup so the user can inspect it)
    Ok(())
}

fn strip_adblock_section(hosts: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for line in hosts.lines() {
        if line.trim() == BLOCK_START {
            inside = true;
            continue;
        }
        if line.trim() == BLOCK_END {
            inside = false;
            continue;
        }
        if !inside {
            out.push_str(line);
            out.push('\n');
        }
    }
    // Trim trailing blank lines
    out.trim_end().to_string() + "\n"
}

fn append_adblock_section(hosts: &str, domains: &HashSet<String>) -> String {
    let timestamp = Local::now().format("%Y-%m-%d %H:%M:%S");
    let mut block = format!(
        "\n{}\n# Generated by adblock-cli v1.0.1 on {}\n# {} domains blocked\n",
        BLOCK_START,
        timestamp,
        format_num(domains.len())
    );

    // Sort for determinism and fast binary search by the OS
    let mut sorted: Vec<&String> = domains.iter().collect();
    sorted.sort_unstable();

    for domain in sorted {
        block.push_str(&format!("0.0.0.0 {}\n", domain));
    }

    block.push_str(BLOCK_END);
    block.push('\n');

    format!("{}{}", hosts.trim_end(), block)
}

fn is_enabled() -> bool {
    read_hosts()
        .map(|h| h.contains(BLOCK_START))
        .unwrap_or(false)
}

// ── DNS flush ─────────────────────────────────────────────────────────────────

fn flush_dns() {
    let status = std::process::Command::new("ipconfig")
        .args(["/flushdns"])
        .output();

    match status {
        Ok(out) if out.status.success() => {
            println!("  {} DNS cache flushed.", "→".cyan());
        }
        _ => {
            println!(
                "  {} Could not flush DNS cache automatically. Run {} manually.",
                "!".yellow(),
                "ipconfig /flushdns".bold()
            );
        }
    }
}

// ── Admin check ───────────────────────────────────────────────────────────────

fn check_admin() -> Result<()> {
    // Test the same write access needed by fs::write without truncating the file.
    let test = Path::new(r"C:\Windows\System32\drivers\etc\hosts");
    match fs::OpenOptions::new().write(true).open(test) {
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            bail!("Administrator privileges are required to modify the hosts file. Approve the Windows elevation prompt and try again.")
        }
        Err(_) => Ok(()), // Other errors handled later during actual write
    }
}

#[cfg(windows)]
fn request_elevation(command: &Command) -> Result<bool> {
    use std::os::windows::ffi::OsStrExt;

    let hosts = Path::new(r"C:\Windows\System32\drivers\etc\hosts");
    match fs::OpenOptions::new().write(true).open(hosts) {
        Ok(_) => return Ok(false),
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {}
        Err(_) => return Ok(false),
    }

    let executable = std::env::current_exe().context("Could not locate adblock.exe")?;
    let executable: Vec<u16> = executable
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    let operation: Vec<u16> = "runas".encode_utf16().chain(Some(0)).collect();
    let parameters: Vec<u16> = format!("--elevated {}", command.as_arg())
        .encode_utf16()
        .chain(Some(0))
        .collect();

    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            window: *mut std::ffi::c_void,
            operation: *const u16,
            file: *const u16,
            parameters: *const u16,
            directory: *const u16,
            show_command: i32,
        ) -> isize;
    }

    // ShellExecuteW's runas verb asks Windows to show its standard UAC prompt.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            executable.as_ptr(),
            parameters.as_ptr(),
            std::ptr::null(),
            1,
        )
    };

    if result <= 32 {
        bail!("AdBlock could not start with Administrator privileges. The Windows prompt may have been cancelled or blocked.");
    }

    Ok(true)
}

#[cfg(not(windows))]
fn request_elevation(_command: &Command) -> Result<bool> {
    Ok(false)
}

// ── Helpers ───────────────────────────────────────────────────────────────────

fn format_num(n: usize) -> String {
    let s = n.to_string();
    let mut result = String::new();
    for (i, c) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            result.push(',');
        }
        result.push(c);
    }
    result.chars().rev().collect()
}

#[cfg(test)]
mod tests {
    use super::Command;

    #[test]
    fn only_hosts_file_mutations_require_elevation() {
        assert!(Command::Enable.requires_admin());
        assert!(Command::Disable.requires_admin());
        assert!(Command::Update.requires_admin());
        assert!(!Command::Status.requires_admin());
    }
}
