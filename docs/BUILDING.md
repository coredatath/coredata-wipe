# Building

## Rust binaries

```sh
cargo test
cargo build --release                                   # native (demo mode outside Windows)
rustup target add x86_64-pc-windows-gnu                 # once
cargo build --release --target x86_64-pc-windows-gnu    # CoreDataWipe.exe and coredata-wipe.exe
```

Cross-compiling from Linux needs `mingw-w64`; `.cargo/config.toml` sets the linker. On Windows, `cargo build --release` with the MSVC toolchain also works.

## Boot package

The script needs root, because the initramfs contains device nodes. It also needs network access to `deb.debian.org`.

```sh
curl -LO https://github.com/PartialVolume/shredos.x86_64/releases/download/v2025.11_32_x86-64_0.43.1/shredos-2025.11_32_x86-64_v0.43.1_20261010.img
sha256sum shredos-*.img          # must match the value in .github/workflows/build.yml
sudo boot/construir_arranque.sh shredos-*.img out/
```

The script:

1. takes the ShredOS root file system from the official image;
2. downloads the pinned Debian packages (shim-signed, grub-efi-amd64-signed, linux-image) and checks them;
3. adds the Debian kernel modules and the start-up scripts;
4. writes `out/` with `SHA256SUMS` and `VERSIONES.txt`.

The application refuses a package whose checksums do not match.

## Installer

```sh
sudo apt install nsis
instalador/construir_instalador.sh target/x86_64-pc-windows-gnu/release out/
# → instalador/salida/CoreDataWipe-<version>-setup.exe
```

The script copies the binaries, the boot package, `LICENSE`, `THIRD_PARTY_NOTICES.md`, the texts from `licenses/` and the boot scripts into the installer. It also generates the list of Rust crates with their licenses.

## Continuous integration

`.github/workflows/build.yml` runs formatting, clippy and tests on Linux and Windows. It also builds the boot package from the official image, verified by SHA-256, and the installer.

`.github/workflows/release.yml` runs when a release is published. It builds the installer from the release's tag and attaches it to the release, together with `SHA256SUMS` and `sources-gpl-<tag>.tar` (the source packages of the GPL components).

To make a release:

1. Update the version in `Cargo.toml`, `crates/gui/recursos/app.rc`, `crates/gui/recursos/app.manifest`, `instalador/instalador.nsi` and `CHANGELOG.md`.
2. Tag the commit with `git tag -a vX.Y.Z -m "CoreData Wipe X.Y.Z"` and push the tag.
3. Create a draft release for that tag, review it and publish it.

Installed copies of the app offer the update as soon as the release is published.
