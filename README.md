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

Download both `adblock.exe` and `install.bat` from the [Releases](../../releases) page into the same folder.

---

## Usage

### Install

Run `install.bat`. It copies `adblock.exe` to your user programs folder and adds that folder to your user `PATH` automatically—no manual PATH setup required. Open a new Command Prompt after installation so Windows picks up the updated PATH.

### Commands

`enable`, `disable`, and `update` modify the protected Windows hosts file. AdBlock automatically asks Windows for Administrator permission when needed; approve the UAC prompt to continue.

```bat
adblock enable    rem Download blocklists and enable blocking
adblock disable   rem Remove blocking, restore original hosts
adblock update    rem Re-download blocklists
adblock status    rem Show blocking status and domain count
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
- **GitHub Actions:** Publishing a `v*` tag builds the Windows executable and installer for the GitHub Release.

---

## License

MIT
