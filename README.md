# Whytify

A local-first desktop music player for Windows, built with Rust and Dioxus.
No account, no telemetry, no ads, and no auto-updater.

> **Windows only:** Whytify targets Windows 10 and 11 (x64) with Microsoft Edge WebView2.

![Whytify Library and Player Bar](docs/media/library-local.png)

## Features

- **Local-first storage**: Library, playlists, folders, smart playlists, likes, play history, settings, and offline downloads are stored locally in `%APPDATA%\Whytify` (`WHYTIFY_DATA_DIR` overrides).
- **Library tools**: Playlist folders, M3U8/CSV export, rule-based smart playlists, near-linear duplicate finder with undoable merge, watched local music folders, and an inline tag editor (MP3, FLAC; M4A experimental) with automatic backups.
- **Playback & audio effects**: Loopback audio proxy (`127.0.0.1`) with per-launch token, 10-band graphic EQ and parametric EQ, speed, pitch (Signalsmith Stretch), reverb, bass boost, real-time loudness leveling, ReplayGain / EBU R128 loudness normalization (`-14 LUFS`), crossfade, A–B loop, mini player, and sleep timer.
- **Catalog, fallback & imports**: Unauthenticated YouTube Music catalog (`ytmapi-rs`), optional `yt-dlp` fallback, opt-in SoundCloud / Audius / Jamendo / Internet Archive providers, and Spotify / Apple Music / YouTube playlist import.
- **Opt-in discovery & scrobbling** *(all off by default)*: Synchronized lyrics (YTM / LRCLIB) with optional translation, ListenBrainz & Last.fm scrobbling (secrets stored in Windows Credential Manager), Internet Radio (Radio Browser with ICY metadata stripping), Podcasts (RSS/OPML, per-feed speed, resume, offline downloads), and Discord Rich Presence.
- **Windows integration**: System media controls (SMTC), opt-in global hotkeys (`RegisterHotKey`, no keyboard hooks), automatic pause when the active output/Bluetooth device disconnects, and serverless `whytify://` playlist share & listen-together sessions over public Nostr relays.

| Sound Effects | Privacy Controls |
|---|---|
| ![Sound Effects](docs/media/effects-dark.png) | ![Settings Privacy](docs/media/settings-privacy.png) |

## Install (Windows 10 / 11 x64)

Download either package from [GitHub Releases](https://github.com/suyashyadav21/Whytify/releases):

1. **Installer** (`Whytify-0.3.0-windows-x64-setup.exe`): Per-user install (no administrator rights required), registers `whytify://` links, checks for WebView2, and keeps your data on uninstall unless you explicitly choose to remove it.
2. **Portable** (`Whytify-0.3.0-windows-x64-portable.zip`): Extract anywhere and run `whytify.exe`. Includes `README.md`, `LICENSE`, `NOTICE.md`, `THIRD_PARTY_NOTICES.md`, and `licenses/`. By default, the portable build still stores user data in `%APPDATA%\Whytify`; set `WHYTIFY_DATA_DIR` to a folder next to the executable for a self-contained setup.

### Unsigned Build / SmartScreen Note & Checksum Verification

Release binaries are currently **unsigned**, so Windows Defender SmartScreen may show *"Windows protected your PC"*. Before running a downloaded file, verify its SHA-256 checksum against `SHA256SUMS.txt` from the same release:

```powershell
Get-FileHash .\Whytify-0.3.0-windows-x64-setup.exe -Algorithm SHA256
```

Compare the output hash with the matching line in `SHA256SUMS.txt`. If it matches, click **More info → Run anyway** in SmartScreen.

## First Run

- On first launch, Whytify asks whether you want to download the optional `yt-dlp` audio engine from its official GitHub release (verified against `SHA2-256SUMS`). You can skip this if you only play local files, radio, podcasts, or opt-in open providers.
- Your data lives in `%APPDATA%\Whytify` (override with `WHYTIFY_DATA_DIR`). Backups and a one-click **Delete all my data** action are in **Settings → Privacy**.

## Build from Source

Requires Windows 10/11, MSVC Build Tools, Rust `1.95` (via `rust-toolchain.toml`), and Node.js 22.

```powershell
git clone https://github.com/suyashyadav21/Whytify.git
cd Whytify
cd tools; npm ci; npm run css; cd ..
cargo run --release
```

## Privacy Summary

Whytify has **no account, no telemetry, no analytics, no crash reporting, and no auto-updater**. Optional network integrations (Lyrics, Spotify OAuth, Audius, Jamendo, Internet Archive, ListenBrainz, Last.fm, Internet Radio, Podcasts, Discord Rich Presence) are **off by default** and make no requests until you enable them. Every outbound host is documented in [docs/PRIVACY.md](docs/PRIVACY.md) and inside **Settings → Privacy**.

## FAQ

- **Where are my playlists and settings stored?** In `%APPDATA%\Whytify` (never modified without your action; audio files on disk are only edited when you click **Save** in the Tag Editor).
- **Where are scrobbling tokens stored?** In Windows Credential Manager — never in `settings.json`, logs, or app backups.
- **Does Whytify auto-update?** No. Check [GitHub Releases](https://github.com/suyashyadav21/Whytify/releases) when you want to update.

## Known Limitations

- **Windows only**: Targets Windows 10 and 11 (x64) with Microsoft Edge WebView2.
- **Unsigned builds**: Binaries are not code-signed, so Windows Defender SmartScreen may warn on first run; verify downloaded files against `SHA256SUMS.txt` using `Get-FileHash`.
- **No automatic updates**: Check [GitHub Releases](https://github.com/suyashyadav21/Whytify/releases) to install newer versions.
- **M4A tag editing is experimental**: MP3 and FLAC are tested with real generated fixtures, while M4A tag editing is not yet covered by a real fixture test (automatic pre-edit backups are enabled by default).
- **Unofficial external interfaces**: YouTube, Spotify, Apple Music, SoundCloud, and other third-party interfaces can change or break without notice.
- **15 languages**: Only the original 15 locales are currently available.

## Roadmap

- Migrate off deprecated `rustls` 0.23.47+ API so `rustls` minor/patch updates can resume (currently pinned at `0.23.46`)
- Hindi, Arabic (RTL), and Bengali translations
- Keyboard navigation and screen-reader accessibility pass
- Dedicated user guide (`docs/USER-GUIDE.md`)

## Legal Notice

Whytify is an **unofficial client** and is **not affiliated with, endorsed by, or sponsored by** YouTube, Google, Spotify, Apple, SoundCloud, Last.fm, ListenBrainz, or Radio Browser. Online catalog, stream, lyrics, and playlist-import features rely on public, undocumented interfaces that can break at any time and may not be permitted by those services' terms of service. Whytify is provided for **personal, non-commercial use only**. You are solely responsible for how you use it and for complying with applicable laws and third-party terms. This software is provided **"as is"**, without warranty of any kind.

## Credits

Whytify started as a fork of [OpenWave](https://github.com/bebeyat/openwave) (MIT) and adds provider fallback, scrobbling, podcasts, internet radio, smart playlists, a tag editor, global hotkeys and more.

See [LICENSE](LICENSE), [NOTICE.md](NOTICE.md), and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
