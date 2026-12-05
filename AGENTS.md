# Whytify – agent rules

Whytify is my personal, local-only desktop music player, built on a copy of the
OpenWave codebase (Rust + Dioxus). It is for my own use and is never published.
It is local-first, ad-free, with no account and no telemetry.
Project folder: C:\Projects\Whytify (Windows, PowerShell).

## Hard rules
- Privacy: every network request must be listed in docs/PRIVACY.md. Nothing
  may phone home. No analytics, no telemetry, no crash upload.
- Do not depend on servers run by third parties for core features unless I
  approve it first (the auto-updater must stay disabled).
- Secrets and API keys go in the OS keychain or the user settings file,
  never in the repository.
- Never modify a user's audio file without an explicit Save click.
- Don't invent crate APIs. Check the crate docs. If unsure, ask me.

## Process
- Read docs/ARCHITECTURE.md and CONTRIBUTING.md before changing code.
- For work touching more than 3 files, write a plan artifact first and wait
  for my approval.
- One feature per branch (feat/<name>), small conventional commits
  (feat:, fix:, chore:).
- Update CHANGELOG.md and relevant docs with every feature.
- Windows PowerShell 5 does not support `&&`. Run commands one per line
  and stop at the first failure.

## Definition of done (run each in order, report the output)
1. cargo fmt --check
2. cargo clippy --all-targets -- -D warnings
3. cargo test
4. If styles changed: cd tools; npm ci; npm run css
5. cargo run --release and confirm the feature works; describe or screenshot it.

## Tests
- Upstream tests are gitignored (/tests/, /src/**/*_tests.rs), so do not add
  files named *_tests.rs. Write new unit tests inline in the module
  (#[cfg(test)] mod tests) so they are committed.
- GitHub workflows are unused; the checks below are the only gate.
