# Security Policy

## Reporting a Vulnerability
If you discover a security vulnerability in HaemoASCII (for example in layout import parsing, community download validation, SHA-256 verification, path handling, or Win32 integration), please open a private security advisory on GitHub at:
https://github.com/rajveersinh-is-dev/HaemoASCII/security/advisories/new

## Security Design Notes
- Community downloads enforce strict slug/path validation, extension allowlists, byte-size limits, and SHA-256 verification before writing to disk.
- Privileged manifest keys are stripped from untrusted community metadata.
- Layout export (`.asciilive`) strips personal fields (`notes.items`, `weather.place`, `weather.autoPlace`).
- Global mouse tracking uses polling (`GetCursorPos`/`WindowFromPoint`) only when the desktop is visible—no global keyboard or mouse hooks are installed.
- Settings writes are atomic (`.tmp` + rename) to prevent corruption on crash.
- No telemetry or background network calls are sent without explicit user action.
