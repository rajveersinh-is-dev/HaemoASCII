# Contributing to HaemoASCII

Thank you for your interest in contributing to HaemoASCII!

## Development Setup
1. Install stable Rust (`rustup toolchain install stable`).
2. Clone the repository:
   ```sh
   git clone https://github.com/rajveersinh-is-dev/HaemoASCII.git
   cd HaemoASCII
   ```
3. Verify the workspace builds and passes tests:
   ```sh
   cargo fmt --check
   cargo clippy --workspace --all-targets
   cargo test --workspace
   ```

## Guidelines
- Keep core engine crates (`haemocore`, `ascii-engine`, `renderer`, `settings`, `audio`, `media`, `community`) free of Win32-only dependencies so CI can test them cross-platform.
- Isolate any `unsafe` blocks in `crates/desktop` with concise `// SAFETY:` comments.
- Avoid unnecessary allocations in per-frame rendering paths.
- Update `docs/FEATURE_PARITY.md` honestly when implementing or verifying features.
- Contributions are accepted under the repository's **CC BY-NC-SA 4.0** license (compatible with upstream AsciiLive attribution and share-alike terms).
