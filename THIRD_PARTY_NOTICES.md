# Third-party notices

CoreData Wipe's own source code is licensed under [GPL-3.0-or-later](LICENSE). The installer also distributes the third-party components below, each under its own license. The license texts are in [`licenses/`](licenses), and the installer copies them to `Licencias\` in the installation folder.

## Boot package (`arranque\` in the installation)

`boot/construir_arranque.sh` builds this package from pinned, checksummed upstream artifacts. The exact versions are written to `VERSIONES.txt` inside the package.

| Component | Version | License | Origin | Changes made by CoreData Wipe |
|---|---|---|---|---|
| shim (`shimx64.efi`), signed by Microsoft | 16.1-2~deb13u1 (shim-signed 1.51~1+deb13u1) | BSD-2-Clause and others, see `licenses/debian-shim-signed.copyright.txt` | Debian 13 package `shim-signed` | None (binary copied as is) |
| GRUB (`grubx64.efi`), signed by Debian | 2.12-9+deb13u4 | GPL-3.0-or-later | Debian 13 package `grub-efi-amd64-signed` | None (binary copied as is) |
| Linux kernel and modules, signed by Debian | 6.12.117-1 | GPL-2.0 | Debian 13 package `linux-image-6.12.117+deb13-amd64` | Modules decompressed (`.ko.xz` → `.ko`), signatures kept |
| ShredOS user space, including nwipe | ShredOS 2025.11_32_x86-64_v0.43.1, nwipe 0.43.1 | GPL-2.0 (ShredOS and nwipe). Other packages under their own licenses, see below | Official ShredOS x86-64 image, SHA-256 `c856cfb91ebd525e23caffc284d84764e9d9b5427ee1925783773642e3d50ae4` | ShredOS kernel replaced by the Debian kernel; Debian modules added; three start-up scripts added (`boot/overlay`, GPL-3.0-or-later) |

ShredOS is built with Buildroot and contains many other packages, such as BusyBox, util-linux, dmidecode, nvme-cli and smartmontools, each under its own license. The full list is in the ShredOS source tree and its Buildroot `legal-info` output.

### Getting the source code

CoreData Wipe distributes these components unmodified or with the changes listed above. The corresponding source code is available:

- **This repository** at the release tag: the build scripts, start-up scripts and pinned versions that produce the boot package.
- **GitHub releases:** when a release is published, the release workflow attaches `sources-gpl-<tag>.tar` with the source packages of the components above. Releases published before that workflow existed are covered by the written offer below.
- **On request** for at least three years after each release: email c@coredata.pro. We charge no more than the cost of the medium and shipping.
- **Upstream:** <https://github.com/PartialVolume/shredos.x86_64> (tag `v2025.11_32_x86-64_0.43.1`), <https://github.com/martijnvanbrummelen/nwipe>, and the Debian source packages `shim`, `shim-signed`, `grub2`, `grub-efi-amd64-signed`, `linux` and `linux-signed-amd64` at the versions above (the signed packages have their own source versions: `linux-signed-amd64` 6.12.117+1 builds `linux-image-6.12.117+deb13-amd64` 6.12.117-1) (<https://sources.debian.org>, <https://snapshot.debian.org>).

## Windows application (`CoreDataWipe.exe`, `coredata-wipe.exe`)

| Component | License |
|---|---|
| [Slint](https://slint.dev) 1.19 | Used under GPL-3.0-only (Slint is also available under its Royalty-free and Commercial licenses) |
| Rust crates (about 280: winit, image, serde, clap, chrono, sha2, …) | Mostly MIT or Apache-2.0; also Unicode-3.0, Zlib, BSD-3-Clause, BSL-1.0, ISC |

The installer includes the complete list of crates, with versions and licenses, in `Licencias\terceros\componentes_rust.txt`. It is generated at build time with `cargo tree`.

## Trademarks

Microsoft, Windows and Secure Boot are trademarks of Microsoft Corporation. Debian is a registered trademark of Software in the Public Interest, Inc. ShredOS and nwipe are the names of their respective projects. CoreData Wipe is an independent project and is not affiliated with or endorsed by any of them.
