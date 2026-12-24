# AdBlock CLI

A fast, system-wide ad blocker for Windows. Blocks ads in **every app** — browsers, games, Spotify, Windows apps — by writing a merged blocklist into your hosts file.

No browser extension required. No background process. One `.exe`.

---

## How it works

It downloads domain blocklists from multiple trusted sources, deduplicates them, and writes `0.0.0.0 ads.example.com` entries into `C:\Windows\System32\drivers\etc\hosts`. When any app on your PC tries to connect to an ad domain, Windows resolves it to `0.0.0.0` (nowhere) instantly — before any network traffic leaves your machine.

**Blocklist sources used:**
- Steven Black's unified hosts (ads + malware + fakenews)
- AdGuard DNS filter
- EasyList ad servers
- URLhaus malware filter
- AdAway hosts

Combined: **~200,000+ domains** blocked.

---

## Download

Grab the latest `adblock.exe` from the [Releases](../../releases) page.

---

## Usage

> **Requires running as Administrator** (to write the hosts file).

Right-click `adblock.exe` → **Run as administrator**, or open an elevated terminal:

```
adblock enable    # Download blocklists and enable blocking
adblock disable   # Remove blocking, restore original hosts
adblock update    # Re-download latest blocklists
adblock status    # Show whether blocking is active and how many domains
```

### First time
```
adblock enable
```
This downloads all blocklists (~2–5 seconds), merges them, writes the hosts file, and flushes your DNS cache. Done.

### Keep it fresh
Run `adblock update` once a month to get the latest blocklist updates.

### Turn it off temporarily
```
adblock disable
```
Your original hosts file content is preserved above the adblock section and is fully restored.

---

## Build from source

**Requirements:**
- [Rust](https://rustup.rs/) (stable)
- MinGW-w64 GCC (see `build.bat` — it installs it automatically via winget)

```bat
build.bat
```

The release `.exe` will be at `target\x86_64-pc-windows-gnu\release\adblock.exe`.

Or manually:
```
cargo build --release
```

---

## Notes

- **Backup:** Your original hosts file is backed up to `hosts.adblock.bak` before any changes.
- **DNS flush:** `ipconfig /flushdns` runs automatically after enable/disable.
- **No internet required after first run:** Use `adblock update` only when you want fresh lists.
- **GitHub Actions:** A `build.yml` workflow is included so every push produces a release `.exe` automatically.

---

## License

MIT
