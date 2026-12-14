# Contributing to CoreData Wipe

Thank you for your interest. Issues and pull requests are welcome in English or Spanish.

## Before you start

- **Bugs and ideas:** open an issue first, so we can agree on the approach before you write code.
- **Security problems:** do not open a public issue. Follow [SECURITY.md](SECURITY.md).
- **Bugs that could erase the wrong machine or the wrong disk** (for example a serial check that can be bypassed) count as security problems.

## Never test on a machine you care about

The real code path destroys every internal disk. Develop and test with:

- `cargo test`, which covers templates, Secure Boot analysis, the machine check, PDF generation and the boot plan;
- the demo mode of the interface: run it on Linux, or on Windows with `CDWIPE_DEMO=1`, and it writes to a folder instead of the disk;
- `coredata-wipe preparar --simular <folder> --inventario ejemplos/inventario_simulado.json`, which writes the exact files that would go to the EFI and CDWIPE partitions;
- the QEMU lab in `boot/laboratorio` and the virtual machine plan in [docs/TESTING.md](docs/TESTING.md).

## Development setup

You need:

- Rust stable (see `rust-version` in `Cargo.toml`).
- For Windows builds from Linux: `rustup target add x86_64-pc-windows-gnu` and `mingw-w64`.
- For the boot package: `mtools`, `zstd`, `xz-utils`, `kmod` and `python3`, run as root.
- For the installer: `nsis`.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

CI runs the same checks on Linux and Windows. Please make sure they pass before you open a pull request.

## Code conventions

- Identifiers, comments and user-facing messages are in Spanish, the project's working language. Keep new code consistent with that.
- Every text the user sees is also translated to English:
  - in `.slint` files, wrap it in `@tr("…")` and add its `msgid`/`msgstr` pair to `crates/gui/translations/en/LC_MESSAGES/coredata-wipe-gui.po`;
  - in Rust, write it with `tr!("…")` (arguments go in order as `{}`) and add the pair to `crates/core/src/i18n_en.rs`.
  `cargo test` fails if a `tr!` text has no English translation or the `{}` placeholders differ.
- Pure logic goes in `crates/core` modules with unit tests. Code that changes the system goes in `crates/core/src/platform` only, and must be reversible by `deshacer`.
- PowerShell scripts receive parameters as `$Params`. They must print a single JSON object on their last line, and call native tools (`bcdedit`, `mountvol`) through the `Nativo` helper.
- Every new source file starts with an SPDX header:
  ```
  // SPDX-FileCopyrightText: 2026 CoreData LLC
  // SPDX-License-Identifier: GPL-3.0-or-later
  ```

## Commits and sign-off

We use the [Developer Certificate of Origin](https://developercertificate.org/) (DCO). Add a `Signed-off-by` line to every commit to certify that you wrote the change, or have the right to submit it under the project license:

```sh
git commit -s -m "Explain what the change does"
```

Keep commits focused, and describe in the message what changed and why.

## Pull requests

- One topic per pull request.
- Describe how you tested the change. If it touches the Windows or boot path, say on which firmware or virtual machine.
- Add tests for new logic, and update the documentation and `CHANGELOG.md` when the behaviour changes.

By contributing, you agree that your contributions are licensed under the GNU General Public License v3.0 or later.
