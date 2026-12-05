# Whytify

A personal, local-first desktop music player built with Rust and Dioxus.

- **Local-first**: library, playlists, likes, history, settings, and offline downloads live in `%APPDATA%\Whytify` (`WHYTIFY_DATA_DIR` overrides). No account, no telemetry, no auto-updater.
- **Playback & Effects**: local audio proxy (`127.0.0.1`), 10-band EQ, speed, pitch, reverb, bass boost, loudness leveling, and crossfade.
- **Catalog & Extras**: YouTube Music catalog (unauthenticated), `yt-dlp` fallback, SoundCloud search, opt-in lyrics (YTM / LRCLIB), playlist import, and serverless `whytify://` share/listen-together links over public Nostr relays.

## Build & Run

```powershell
cd tools; npm ci; npm run css; cd ..
cargo run --release
```

## License

Dual-licensed under MIT OR Apache-2.0. See [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE), and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
