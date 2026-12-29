# HaemoASCII Agent Guidelines

- **Language:** Pure stable Rust (`rust-toolchain.toml`). Do not replace core systems with C#, C++, Python, or JS.
- **No WebView2 in core binary:** Ordinary native wallpapers, gallery UI, and editor must run with zero browser engines.
- **Safety:** Isolate `unsafe` Win32/FFI code inside `crates/desktop` with documented `// SAFETY:` invariants.
- **Quality gates:** Always run `cargo fmt --check`, `cargo clippy --workspace --all-targets`, and `cargo test --workspace` before committing.
- **Honesty:** Never invent benchmark numbers, never mark untested features as verified, and document genuine blockers in `docs/KNOWN_LIMITATIONS.md`.
- **Two-agent limit:** Never run more than 2 parallel subagents.
