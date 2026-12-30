# Working on zetwerk

Zetwerk is a Linux editor for writing on a typeset Typst page. It follows
[Grondwet](https://github.com/jakobjava/grondwet), including the design,
desktop and building chapters. The current UI baseline is 6.1.

- Start with [the architecture](docs/architecture.md) and [the file formats](docs/file-format.md).
  The executable is in `crates/zetwerk`. Most UI work is in `crates/zetwerk-app`.
- Use the existing commands and `Viewer` for both window and agent operations.
  Preserve author attribution, undo, proposals and the user's save permissions.
  Keep private notes and file contents out of logs and fixtures.
- Put UI constants in `crates/zetwerk-app/src/ui/tokens.rs`. Keep document
  type settings independent of UI scale. Test commands without opening a
  window. Check geometry at widths 400, 768 and 1536 with fractional scaling.
- Rust 1.100.0 with rustfmt and Clippy is the checked toolchain. Prepare the
  cache with `cargo fetch --locked --target x86_64-unknown-linux-gnu`.
  Run `./scripts/check.sh` with Neovim 0.12.7 for the reference tests.
  Set `ZETWERK_NVIM` to its absolute path or see the README for discovery.
  It runs offline. Keep Cargo.lock in sync and explain new dependencies.
- For a regression, add a reproducer and check both the focused tests and
  the full gate. Update affected help, docs and architectural decisions.
