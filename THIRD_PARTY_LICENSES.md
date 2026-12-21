# Third-Party Licenses & Notices

This document lists the third-party open-source components included in or used by **FerriShelves** (`v1.0.0`), derived from `Cargo.lock` via `cargo metadata --format-version 1 --locked`.

## 1. Summary

- **Direct Rust crate dependencies**: 16
- **Total resolved Rust crates in `Cargo.lock`**: 478
- **Embedded C libraries**: SQLite (Public Domain), compiled via `libsqlite3-sys` (`rusqlite` `bundled` feature); `aws-lc-sys` (`ISC AND (Apache-2.0 OR ISC) AND OpenSSL`) via `ureq` `rustls` feature.
- **Embedded fallback fonts**: Default fonts bundled by `epaint_default_fonts` (`OFL-1.1` and `Ubuntu-font-1.0`).
- **Animated vector icons**: `animateicons` + `animateicons-egui` (`lucide` collection) under `MIT`.
- **Landing page (`landing/`)**: Pure HTML, CSS, and vanilla JavaScript with zero third-party runtime libraries or external CDNs.
- **Copyleft note**: Every resolved Rust crate is available under a permissive license (crates with an optional `LGPL-2.1-or-later` alternative, such as `r-efi`, are dual/triple-licensed under `MIT OR Apache-2.0`).

### License Distribution Across Resolved Rust Crates

| SPDX License Expression | Crate Count |
| --- | ---: |
| `MIT OR Apache-2.0` | 207 |
| `MIT` | 107 |
| `Apache-2.0 OR MIT` | 50 |
| `Unicode-3.0` | 18 |
| `Apache-2.0` | 16 |
| `MIT/Apache-2.0` | 16 |
| `Zlib OR Apache-2.0 OR MIT` | 12 |
| `MIT OR Apache-2.0 OR Zlib` | 6 |
| `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | 5 |
| `Unlicense OR MIT` | 4 |
| `Zlib` | 4 |
| `ISC` | 3 |
| `BSD-3-Clause` | 3 |
| `BSL-1.0` | 2 |
| `CC0-1.0 OR MIT-0 OR Apache-2.0` | 2 |
| `MIT OR Zlib OR Apache-2.0` | 2 |
| `BSD-3-Clause OR Apache-2.0` | 2 |
| `BSD-3-Clause OR MIT OR Apache-2.0` | 2 |
| `(MIT OR Apache-2.0) AND Unicode-3.0` | 2 |
| `BSD-2-Clause OR Apache-2.0 OR MIT` | 2 |
| `0BSD OR MIT OR Apache-2.0` | 1 |
| `BSD-2-Clause` | 1 |
| `ISC AND (Apache-2.0 OR ISC)` | 1 |
| `ISC AND (Apache-2.0 OR ISC) AND Apache-2.0 AND MIT AND BSD-3-Clause AND (Apache-2.0 OR ISC OR MIT) AND (Apache-2.0 OR ISC OR MIT-0)` | 1 |
| `MIT / Apache-2.0` | 1 |
| `Apache-2.0 AND MIT` | 1 |
| `(MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0` | 1 |
| `MIT OR Apache-2.0 OR LGPL-2.1-or-later` | 1 |
| `Apache-2.0 AND ISC` | 1 |
| `Apache-2.0/MIT` | 1 |
| `Apache-2.0 OR ISC OR MIT` | 1 |
| `Apache-2.0 OR GPL-2.0-only` | 1 |
| `CDLA-Permissive-2.0` | 1 |

## 2. Direct Rust Dependencies

| Crate | Version | License (SPDX) | Purpose | Repository |
| --- | --- | --- | --- | --- |
| `animateicons` | `0.1.2` | `MIT` | Animated vector icon library (Lucide collection + egui widget adapter) | [https://github.com/vguardiola/animateicons-rs](https://github.com/vguardiola/animateicons-rs) |
| `chrono` | `0.4.46` | `MIT OR Apache-2.0` | Date and time handling for timestamps, backups, and recent libraries | [https://github.com/chronotope/chrono](https://github.com/chronotope/chrono) |
| `eframe` | `0.38.1` | `MIT OR Apache-2.0` | Cross-platform native application shell and GPU renderer for egui | [https://github.com/emilk/egui/tree/main/crates/eframe](https://github.com/emilk/egui/tree/main/crates/eframe) |
| `egui` | `0.38.1` | `MIT OR Apache-2.0` | Immediate-mode GUI framework for the desktop studio and reader | [https://github.com/emilk/egui](https://github.com/emilk/egui) |
| `image` | `0.25.10` | `MIT OR Apache-2.0` | Image decoding and encoding (PNG, JPEG, WebP, GIF, BMP) for covers and icons | [https://github.com/image-rs/image](https://github.com/image-rs/image) |
| `open` | `5.4.5` | `MIT` | Opening local files and directories with the OS default handler | [https://github.com/Byron/open-rs](https://github.com/Byron/open-rs) |
| `quick-xml` | `0.42.0` | `MIT` | Streaming XML/XHTML parser for EPUB, OPF, FB2, DOCX, ODT, and feeds | [https://github.com/tafia/quick-xml](https://github.com/tafia/quick-xml) |
| `rfd` | `0.18.0` | `MIT` | Native OS file and folder dialogs | [https://github.com/PolyMeilex/rfd](https://github.com/PolyMeilex/rfd) |
| `rusqlite` | `0.43.0` | `MIT` | Embedded SQLite bindings (bundled) for Calibre metadata.db compatibility | [https://github.com/rusqlite/rusqlite](https://github.com/rusqlite/rusqlite) |
| `serde` | `1.0.230` | `MIT OR Apache-2.0` | Serialization and deserialization framework | [https://github.com/serde-rs/serde](https://github.com/serde-rs/serde) |
| `serde_json` | `1.0.157` | `MIT OR Apache-2.0` | JSON serialization for preferences, recent libraries, and data exchange | [https://github.com/serde-rs/json](https://github.com/serde-rs/json) |
| `tiny_http` | `0.12.0` | `MIT OR Apache-2.0` | Lightweight embedded HTTP server for local Web Library and OPDS catalog | [https://github.com/tiny-http/tiny-http](https://github.com/tiny-http/tiny-http) |
| `ureq` | `3.6.0` | `MIT OR Apache-2.0` | Minimal blocking HTTP/TLS client for news feeds and online metadata lookups | [https://github.com/algesten/ureq](https://github.com/algesten/ureq) |
| `uuid` | `1.29.3` | `Apache-2.0 OR MIT` | UUID v4 generation for Calibre book identifiers and temporary directories | [https://github.com/uuid-rs/uuid](https://github.com/uuid-rs/uuid) |
| `winit` | `0.30.13` | `Apache-2.0` | macOS-only window/event-loop extension trait (EventLoopBuilderExtMacOS) | [https://github.com/rust-windowing/winit](https://github.com/rust-windowing/winit) |
| `zip` | `9.10.0` | `MIT` | ZIP/DEFLATE archive reading and writing for EPUB, CBZ, DOCX, and ODT | [https://github.com/zip-rs/zip2](https://github.com/zip-rs/zip2) |

## 3. Notable Embedded Components & Non-MIT/Apache Notices

- **SQLite (`libsqlite3-sys`)**: SQLite source code is dedicated to the **Public Domain** (<https://www.sqlite.org/copyright.html>). The Rust wrapper `libsqlite3-sys` is licensed under `MIT`.
- **Default UI Fonts (`epaint_default_fonts`)**: Bundles fallback fonts licensed under the **SIL Open Font License 1.1 (`OFL-1.1`)** and the **Ubuntu Font Licence 1.0 (`Ubuntu-font-1.0`)**, in addition to `MIT OR Apache-2.0` for the crate code.
- **Mozilla Root Certificates (`webpki-roots`)**: Licensed under **Community Data License Agreement – Permissive – Version 2.0 (`CDLA-Permissive-2.0`)**.
- **Cryptography (`aws-lc-rs`, `aws-lc-sys`, `rustls`)**: `aws-lc-sys` uses Apache-2.0/ISC/OpenSSL notices; `rustls` is licensed under `Apache-2.0 OR ISC OR MIT`.
- **Unicode Data Crates (`icu_*`, `unicode-*`, etc.)**: Licensed under **Unicode License v3 (`Unicode-3.0`)**.

## 4. Optional External Runtime Tools & Compatibility Notices

FerriShelves does **not** statically link, dynamically link, or bundle the following external tools. If installed by the user on the host operating system, FerriShelves may invoke them as separate child processes:

| External Tool | Upstream Project | Typical License | Optional Role |
| --- | --- | --- | --- |
| `pdfinfo`, `pdftoppm`, `pdftotext` | Poppler (`poppler-utils`) | GPL-2.0 / GPL-3.0 | Native multi-page PDF rasterization and text extraction |
| `antiword` / `catdoc` | Antiword / Catdoc | GPL-2.0 | Optional fallback extraction for legacy `.doc` files |
| `ebook-convert` | Calibre | GPL-3.0 | Optional external fallback converter if installed at `/usr/bin/ebook-convert` |

> **Calibre Compatibility Notice**: FerriShelves is an independent clean-room Rust implementation designed for interoperability with Calibre's `metadata.db` SQLite schema, `metadata.opf` files, and standard e-book formats. FerriShelves does not include or redistribute Calibre source code or binaries. "Calibre" is a trademark/project of Kovid Goyal.

## 5. Complete Resolved Rust Crate Inventory

The table below lists all **478** third-party crates resolved in `Cargo.lock`.

| Crate | Version | License (SPDX) | Source / Repository |
| --- | --- | --- | --- |
| `ab_glyph` | `0.2.33` | `Apache-2.0` | https://github.com/alexheretic/ab-glyph |
| `ab_glyph_rasterizer` | `0.1.10` | `Apache-2.0` | https://github.com/alexheretic/ab-glyph |
| `accesskit` | `0.25.2` | `MIT OR Apache-2.0` | https://github.com/AccessKit/accesskit |
| `accesskit_atspi_common` | `0.21.2` | `MIT OR Apache-2.0` | https://github.com/AccessKit/accesskit |
| `accesskit_consumer` | `0.39.3` | `MIT OR Apache-2.0` | https://github.com/AccessKit/accesskit |
| `accesskit_ios` | `0.3.0` | `MIT OR Apache-2.0` | https://github.com/AccessKit/accesskit |
| `accesskit_macos` | `0.27.3` | `MIT OR Apache-2.0` | https://github.com/AccessKit/accesskit |
| `accesskit_unix` | `0.24.2` | `MIT OR Apache-2.0` | https://github.com/AccessKit/accesskit |
| `accesskit_windows` | `0.35.3` | `MIT OR Apache-2.0` | https://github.com/AccessKit/accesskit |
| `accesskit_winit` | `0.34.3` | `Apache-2.0` | https://github.com/AccessKit/accesskit |
| `adler2` | `2.0.1` | `0BSD OR MIT OR Apache-2.0` | https://github.com/oyvindln/adler2 |
| `ahash` | `0.8.17` | `MIT OR Apache-2.0` | https://github.com/tkaitchuck/ahash |
| `allocator-api2` | `0.2.22` | `MIT OR Apache-2.0` | https://github.com/zakarumych/allocator-api2 |
| `android-activity` | `0.6.2` | `MIT OR Apache-2.0` | https://github.com/rust-mobile/android-activity |
| `android_system_properties` | `0.1.7` | `MIT OR Apache-2.0` | https://github.com/nical/android_system_properties |
| `animateicons` | `0.1.2` | `MIT` | https://github.com/vguardiola/animateicons-rs |
| `animateicons-core` | `0.1.2` | `MIT` | https://github.com/vguardiola/animateicons-rs |
| `animateicons-egui` | `0.1.2` | `MIT` | https://github.com/vguardiola/animateicons-rs |
| `arboard` | `3.7.0` | `MIT OR Apache-2.0` | https://github.com/1Password/arboard |
| `arrayref` | `0.3.9` | `BSD-2-Clause` | https://github.com/droundy/arrayref |
| `arrayvec` | `0.7.9` | `MIT OR Apache-2.0` | https://github.com/bluss/arrayvec |
| `as-raw-xcb-connection` | `1.0.1` | `MIT OR Apache-2.0` | https://github.com/psychon/as-raw-xcb-connection |
| `ascii` | `1.1.0` | `Apache-2.0 OR MIT` | https://github.com/tomprogrammer/rust-ascii |
| `ash` | `0.38.0+1.3.281` | `MIT OR Apache-2.0` | https://github.com/ash-rs/ash |
| `async-broadcast` | `0.7.2` | `MIT OR Apache-2.0` | https://github.com/smol-rs/async-broadcast |
| `async-channel` | `2.5.0` | `Apache-2.0 OR MIT` | https://github.com/smol-rs/async-channel |
| `async-executor` | `1.14.1` | `Apache-2.0 OR MIT` | https://github.com/smol-rs/async-executor |
| `async-io` | `2.7.0` | `Apache-2.0 OR MIT` | https://github.com/smol-rs/async-io |
| `async-lock` | `3.5.0` | `Apache-2.0 OR MIT` | https://github.com/smol-rs/async-lock |
| `async-process` | `2.6.0` | `Apache-2.0 OR MIT` | https://github.com/smol-rs/async-process |
| `async-recursion` | `1.2.0` | `MIT OR Apache-2.0` | https://github.com/dcchut/async-recursion |
| `async-signal` | `0.2.15` | `Apache-2.0 OR MIT` | https://github.com/smol-rs/async-signal |
| `async-task` | `4.8.0` | `Apache-2.0 OR MIT` | https://github.com/smol-rs/async-task |
| `async-trait` | `0.1.92` | `MIT OR Apache-2.0` | https://github.com/dtolnay/async-trait |
| `atomic-waker` | `1.1.2` | `Apache-2.0 OR MIT` | https://github.com/smol-rs/atomic-waker |
| `atspi` | `0.29.0` | `Apache-2.0 OR MIT` | https://github.com/odilia-app/atspi |
| `atspi-common` | `0.13.0` | `Apache-2.0 OR MIT` | https://github.com/odilia-app/atspi |
| `atspi-proxies` | `0.13.0` | `Apache-2.0 OR MIT` | https://github.com/odilia-app/atspi |
| `autocfg` | `1.5.2` | `Apache-2.0 OR MIT` | https://github.com/cuviper/autocfg |
| `aws-lc-rs` | `1.20.0` | `ISC AND (Apache-2.0 OR ISC)` | https://github.com/aws/aws-lc-rs |
| `aws-lc-sys` | `0.48.0` | `ISC AND (Apache-2.0 OR ISC) AND Apache-2.0 AND MIT AND BSD-3-Clause AND (Apache-2.0 OR ISC OR MIT) AND (Apache-2.0 OR ISC OR MIT-0)` | https://github.com/aws/aws-lc-rs |
| `base64` | `0.23.1` | `MIT OR Apache-2.0` | https://github.com/marshallpierce/rust-base64 |
| `bit-set` | `0.10.0` | `Apache-2.0 OR MIT` | https://github.com/contain-rs/bit-set |
| `bit-vec` | `0.9.1` | `Apache-2.0 OR MIT` | https://github.com/contain-rs/bit-vec |
| `bitflags` | `1.3.2` | `MIT/Apache-2.0` | https://github.com/bitflags/bitflags |
| `bitflags` | `2.13.2` | `MIT OR Apache-2.0` | https://github.com/bitflags/bitflags |
| `block2` | `0.5.1` | `MIT` | https://github.com/madsmtm/objc2 |
| `block2` | `0.6.2` | `MIT` | https://github.com/madsmtm/objc2 |
| `blocking` | `1.7.0` | `Apache-2.0 OR MIT` | https://github.com/smol-rs/blocking |
| `bumpalo` | `3.20.4` | `MIT OR Apache-2.0` | https://github.com/fitzgen/bumpalo |
| `bytemuck` | `1.25.2` | `Zlib OR Apache-2.0 OR MIT` | https://github.com/Lokathor/bytemuck |
| `bytemuck_derive` | `1.12.1` | `Zlib OR Apache-2.0 OR MIT` | https://github.com/Lokathor/bytemuck |
| `byteorder-lite` | `0.1.0` | `Unlicense OR MIT` | https://github.com/image-rs/byteorder-lite |
| `bytes` | `1.12.2` | `MIT` | https://github.com/tokio-rs/bytes |
| `calloop` | `0.13.0` | `MIT` | https://github.com/Smithay/calloop |
| `calloop` | `0.14.5` | `MIT` | https://github.com/Smithay/calloop |
| `calloop-wayland-source` | `0.3.0` | `MIT` | https://github.com/smithay/calloop-wayland-source |
| `calloop-wayland-source` | `0.4.2` | `MIT` | https://github.com/smithay/calloop-wayland-source |
| `cc` | `1.15.0` | `MIT OR Apache-2.0` | https://github.com/rust-lang/cc-rs |
| `cfg-if` | `1.0.5` | `MIT OR Apache-2.0` | https://github.com/rust-lang/cfg-if |
| `cfg_aliases` | `0.2.2` | `MIT` | https://github.com/katharostech/cfg_aliases |
| `cgl` | `0.3.2` | `MIT / Apache-2.0` | https://github.com/servo/cgl-rs |
| `chrono` | `0.4.46` | `MIT OR Apache-2.0` | https://github.com/chronotope/chrono |
| `chunked_transfer` | `1.5.0` | `MIT OR Apache-2.0` | https://github.com/frewsxcv/rust-chunked-transfer |
| `clipboard-win` | `5.5.0` | `BSL-1.0` | https://github.com/DoumanAsh/clipboard-win |
| `cmake` | `0.1.58` | `MIT OR Apache-2.0` | https://github.com/rust-lang/cmake-rs |
| `codespan-reporting` | `0.13.1` | `Apache-2.0` | https://github.com/brendanzab/codespan |
| `color` | `0.3.3` | `Apache-2.0 OR MIT` | https://github.com/linebender/color |
| `color_quant` | `1.1.0` | `MIT` | https://github.com/image-rs/color_quant.git |
| `concurrent-queue` | `2.5.0` | `Apache-2.0 OR MIT` | https://github.com/smol-rs/concurrent-queue |
| `constant_time_eq` | `0.6.2` | `CC0-1.0 OR MIT-0 OR Apache-2.0` | https://codeberg.org/cesarb/constant_time_eq |
| `core-foundation` | `0.9.4` | `MIT OR Apache-2.0` | https://github.com/servo/core-foundation-rs |
| `core-foundation-sys` | `0.8.7` | `MIT OR Apache-2.0` | https://github.com/servo/core-foundation-rs |
| `core-graphics` | `0.23.2` | `MIT OR Apache-2.0` | https://github.com/servo/core-foundation-rs |
| `core-graphics-types` | `0.1.3` | `MIT OR Apache-2.0` | https://github.com/servo/core-foundation-rs |
| `crc32fast` | `1.5.6` | `MIT OR Apache-2.0` | https://github.com/srijs/rust-crc32fast |
| `crossbeam-utils` | `0.8.23` | `MIT OR Apache-2.0` | https://github.com/crossbeam-rs/crossbeam |
| `crunchy` | `0.2.4` | `MIT` | https://github.com/eira-fransham/crunchy |
| `cursor-icon` | `1.2.0` | `MIT OR Apache-2.0 OR Zlib` | https://github.com/rust-windowing/cursor-icon |
| `dispatch` | `0.2.0` | `MIT` | http://github.com/SSheldon/rust-dispatch |
| `dispatch2` | `0.3.1` | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |
| `displaydoc` | `0.2.7` | `MIT OR Apache-2.0` | https://github.com/yaahc/displaydoc |
| `dlib` | `0.5.3` | `MIT` | https://github.com/elinorbgr/dlib |
| `document-features` | `0.2.12` | `MIT OR Apache-2.0` | https://github.com/slint-ui/document-features |
| `downcast-rs` | `1.2.1` | `MIT/Apache-2.0` | https://github.com/marcianx/downcast-rs |
| `dpi` | `0.1.2` | `Apache-2.0 AND MIT` | https://github.com/rust-windowing/winit |
| `dunce` | `1.0.5` | `CC0-1.0 OR MIT-0 OR Apache-2.0` | https://gitlab.com/kornelski/dunce |
| `ecolor` | `0.38.1` | `MIT OR Apache-2.0` | https://github.com/emilk/egui |
| `eframe` | `0.38.1` | `MIT OR Apache-2.0` | https://github.com/emilk/egui/tree/main/crates/eframe |
| `egui` | `0.38.1` | `MIT OR Apache-2.0` | https://github.com/emilk/egui |
| `egui-wgpu` | `0.38.1` | `MIT OR Apache-2.0` | https://github.com/emilk/egui/tree/main/crates/egui-wgpu |
| `egui-winit` | `0.38.1` | `MIT OR Apache-2.0` | https://github.com/emilk/egui/tree/main/crates/egui-winit |
| `egui_glow` | `0.38.1` | `MIT OR Apache-2.0` | https://github.com/emilk/egui/tree/main/crates/egui_glow |
| `egui_system_font_provider` | `0.38.1` | `MIT OR Apache-2.0` | https://github.com/emilk/egui/tree/main/crates/egui_system_font_provider |
| `either` | `1.19.0` | `MIT OR Apache-2.0` | https://github.com/rayon-rs/either |
| `emath` | `0.38.1` | `MIT OR Apache-2.0` | https://github.com/emilk/egui/tree/main/crates/emath |
| `endi` | `1.1.1` | `MIT` | https://github.com/zeenix/endi |
| `enumflags2` | `0.7.12` | `MIT OR Apache-2.0` | https://github.com/meithecatte/enumflags2 |
| `enumflags2_derive` | `0.7.12` | `MIT OR Apache-2.0` | https://github.com/meithecatte/enumflags2 |
| `epaint` | `0.38.1` | `MIT OR Apache-2.0` | https://github.com/emilk/egui/tree/main/crates/epaint |
| `epaint_default_fonts` | `0.38.1` | `(MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0` | https://github.com/emilk/egui/tree/main/crates/epaint_default_fonts |
| `equivalent` | `1.0.3` | `Apache-2.0 OR MIT` | https://github.com/indexmap-rs/equivalent |
| `errno` | `0.3.15` | `MIT OR Apache-2.0` | https://github.com/lambda-fairy/rust-errno |
| `error-code` | `3.4.0` | `BSL-1.0` | https://github.com/DoumanAsh/error-code |
| `euclid` | `0.22.14` | `MIT OR Apache-2.0` | https://github.com/servo/euclid |
| `event-listener` | `5.4.2` | `Apache-2.0 OR MIT` | https://github.com/smol-rs/event-listener |
| `event-listener-strategy` | `0.5.4` | `Apache-2.0 OR MIT` | https://github.com/smol-rs/event-listener-strategy |
| `fallible-iterator` | `0.3.0` | `MIT/Apache-2.0` | https://github.com/sfackler/rust-fallible-iterator |
| `fallible-streaming-iterator` | `0.1.9` | `MIT/Apache-2.0` | https://github.com/sfackler/fallible-streaming-iterator |
| `fastrand` | `2.5.0` | `Apache-2.0 OR MIT` | https://github.com/smol-rs/fastrand |
| `fax` | `0.2.7` | `MIT` | https://github.com/pdf-rs/fax |
| `fdeflate` | `0.3.7` | `MIT OR Apache-2.0` | https://github.com/image-rs/fdeflate |
| `fearless_simd` | `1.4.0` | `Apache-2.0 OR MIT` | https://github.com/linebender/fearless_simd |
| `fearless_simd_macros` | `0.1.0` | `Apache-2.0 OR MIT` | https://github.com/linebender/fearless_simd |
| `find-msvc-tools` | `0.1.18` | `MIT OR Apache-2.0` | https://github.com/rust-lang/cc-rs |
| `fixedbitset` | `0.5.9` | `MIT OR Apache-2.0` | https://github.com/petgraph/fixedbitset |
| `flate2` | `1.1.11` | `MIT OR Apache-2.0` | https://github.com/rust-lang/flate2-rs |
| `foldhash` | `0.1.5` | `Zlib` | https://github.com/orlp/foldhash |
| `foldhash` | `0.2.0` | `Zlib` | https://github.com/orlp/foldhash |
| `font-types` | `0.12.7` | `MIT OR Apache-2.0` | https://github.com/googlefonts/fontations |
| `fontique` | `0.13.0` | `Apache-2.0 OR MIT` | https://github.com/linebender/parley |
| `foreign-types` | `0.5.0` | `MIT/Apache-2.0` | https://github.com/sfackler/foreign-types |
| `foreign-types-macros` | `0.2.4` | `MIT/Apache-2.0` | https://github.com/sfackler/foreign-types |
| `foreign-types-shared` | `0.3.1` | `MIT/Apache-2.0` | https://github.com/sfackler/foreign-types |
| `form_urlencoded` | `1.2.3` | `MIT OR Apache-2.0` | https://github.com/servo/rust-url |
| `futures-core` | `0.3.34` | `MIT OR Apache-2.0` | https://github.com/rust-lang/futures-rs |
| `futures-io` | `0.3.34` | `MIT OR Apache-2.0` | https://github.com/rust-lang/futures-rs |
| `futures-lite` | `2.7.0` | `Apache-2.0 OR MIT` | https://github.com/smol-rs/futures-lite |
| `futures-macro` | `0.3.34` | `MIT OR Apache-2.0` | https://github.com/rust-lang/futures-rs |
| `futures-task` | `0.3.34` | `MIT OR Apache-2.0` | https://github.com/rust-lang/futures-rs |
| `futures-util` | `0.3.34` | `MIT OR Apache-2.0` | https://github.com/rust-lang/futures-rs |
| `gethostname` | `1.1.0` | `Apache-2.0` | https://codeberg.org/swsnr/gethostname.rs.git |
| `getrandom` | `0.2.17` | `MIT OR Apache-2.0` | https://github.com/rust-random/getrandom |
| `getrandom` | `0.4.4` | `MIT OR Apache-2.0` | https://github.com/rust-random/getrandom |
| `gif` | `0.14.2` | `MIT OR Apache-2.0` | https://github.com/image-rs/image-gif |
| `gl_generator` | `0.14.0` | `Apache-2.0` | https://github.com/brendanzab/gl-rs/ |
| `glifo` | `0.5.0` | `Apache-2.0 OR MIT` | https://github.com/linebender/vello |
| `glow` | `0.17.0` | `MIT OR Apache-2.0 OR Zlib` | https://github.com/grovesNL/glow |
| `glutin` | `0.32.3` | `Apache-2.0` | https://github.com/rust-windowing/glutin |
| `glutin-winit` | `0.5.0` | `MIT` | https://github.com/rust-windowing/glutin |
| `glutin_egl_sys` | `0.7.1` | `Apache-2.0` | https://github.com/rust-windowing/glutin |
| `glutin_glx_sys` | `0.6.1` | `Apache-2.0` | https://github.com/rust-windowing/glutin |
| `glutin_wgl_sys` | `0.6.1` | `Apache-2.0` | https://github.com/rust-windowing/glutin |
| `gpu-allocator` | `0.28.0` | `MIT OR Apache-2.0` | https://github.com/Traverse-Research/gpu-allocator |
| `guillotiere` | `0.7.0` | `MIT/Apache-2.0` | https://github.com/nical/guillotiere |
| `half` | `2.7.1` | `MIT OR Apache-2.0` | https://github.com/VoidStarKat/half-rs |
| `harfrust` | `0.15.0` | `MIT` | https://github.com/harfbuzz/harfrust |
| `hashbrown` | `0.15.5` | `MIT OR Apache-2.0` | https://github.com/rust-lang/hashbrown |
| `hashbrown` | `0.16.1` | `MIT OR Apache-2.0` | https://github.com/rust-lang/hashbrown |
| `hashbrown` | `0.17.2` | `MIT OR Apache-2.0` | https://github.com/rust-lang/hashbrown |
| `hashlink` | `0.12.3` | `MIT OR Apache-2.0` | https://github.com/djc/hashlink |
| `hermit-abi` | `0.5.3` | `MIT OR Apache-2.0` | https://github.com/hermit-os/hermit-rs |
| `hex` | `0.4.3` | `MIT OR Apache-2.0` | https://github.com/KokaKiwi/rust-hex |
| `http` | `1.6.0` | `MIT OR Apache-2.0` | https://github.com/hyperium/http |
| `httparse` | `1.10.1` | `MIT OR Apache-2.0` | https://github.com/seanmonstar/httparse |
| `httpdate` | `1.0.4` | `MIT OR Apache-2.0` | https://github.com/pyfisch/httpdate |
| `iana-time-zone` | `0.1.65` | `MIT OR Apache-2.0` | https://github.com/strawlab/iana-time-zone |
| `iana-time-zone-haiku` | `0.1.2` | `MIT OR Apache-2.0` | https://github.com/strawlab/iana-time-zone |
| `icu_collections` | `2.4.0` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `icu_locale_core` | `2.4.0` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `icu_normalizer` | `2.4.0` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `icu_normalizer_data` | `2.4.0` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `icu_properties` | `2.4.0` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `icu_properties_data` | `2.4.0` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `icu_provider` | `2.4.0` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `idna` | `1.1.0` | `MIT OR Apache-2.0` | https://github.com/servo/rust-url/ |
| `idna_adapter` | `1.2.2` | `Apache-2.0 OR MIT` | https://github.com/hsivonen/idna_adapter |
| `image` | `0.25.10` | `MIT OR Apache-2.0` | https://github.com/image-rs/image |
| `image-webp` | `0.2.5` | `MIT OR Apache-2.0` | https://github.com/image-rs/image-webp |
| `indexmap` | `2.15.0` | `Apache-2.0 OR MIT` | https://github.com/indexmap-rs/indexmap |
| `is-docker` | `0.2.0` | `MIT` | https://github.com/TheLarkInn/is-docker |
| `is-wsl` | `0.4.0` | `MIT` | https://github.com/TheLarkInn/is-wsl |
| `itertools` | `0.15.0` | `MIT OR Apache-2.0` | https://github.com/rust-itertools/itertools |
| `itoa` | `1.0.19` | `MIT OR Apache-2.0` | https://github.com/dtolnay/itoa |
| `jni` | `0.22.5` | `MIT OR Apache-2.0` | https://github.com/jni-rs/jni-rs |
| `jni-macros` | `0.22.5` | `MIT OR Apache-2.0` | https://github.com/jni-rs/jni-rs |
| `jni-sys` | `0.3.1` | `MIT OR Apache-2.0` | https://github.com/jni-rs/jni-sys |
| `jni-sys` | `0.4.1` | `MIT OR Apache-2.0` | https://github.com/jni-rs/jni-sys |
| `jni-sys-macros` | `0.4.1` | `MIT OR Apache-2.0` | https://github.com/jni-rs/jni-sys |
| `jobserver` | `0.1.36` | `MIT OR Apache-2.0` | https://github.com/rust-lang/jobserver-rs |
| `js-sys` | `0.3.107` | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/js-sys |
| `khronos-egl` | `6.0.0` | `MIT/Apache-2.0` | https://github.com/timothee-haudebourg/khronos-egl |
| `khronos_api` | `3.1.0` | `Apache-2.0` | https://github.com/brendanzab/gl-rs/ |
| `kurbo` | `0.13.2` | `Apache-2.0 OR MIT` | https://github.com/linebender/kurbo |
| `libc` | `0.2.192` | `MIT OR Apache-2.0` | https://github.com/rust-lang/libc |
| `libloading` | `0.8.9` | `ISC` | https://github.com/nagisa/rust_libloading/ |
| `libm` | `0.2.16` | `MIT` | https://github.com/rust-lang/compiler-builtins |
| `libredox` | `0.1.25` | `MIT` | https://gitlab.redox-os.org/redox-os/libredox.git |
| `libsqlite3-sys` | `0.40.0` | `MIT` | https://github.com/rusqlite/rusqlite |
| `linebender_resource_handle` | `0.1.1` | `Apache-2.0 OR MIT` | https://github.com/linebender/raw_resource_handle |
| `linux-raw-sys` | `0.12.1` | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | https://github.com/sunfishcode/linux-raw-sys |
| `linux-raw-sys` | `0.4.15` | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | https://github.com/sunfishcode/linux-raw-sys |
| `litemap` | `0.8.3` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `litrs` | `1.1.0` | `MIT OR Apache-2.0` | https://github.com/LukasKalbertodt/litrs |
| `lock_api` | `0.4.14` | `MIT OR Apache-2.0` | https://github.com/Amanieu/parking_lot |
| `log` | `0.4.35` | `MIT OR Apache-2.0` | https://github.com/rust-lang/log |
| `memchr` | `2.8.4` | `Unlicense OR MIT` | https://github.com/BurntSushi/memchr |
| `memmap2` | `0.9.12` | `MIT OR Apache-2.0` | https://github.com/RazrFalcon/memmap2-rs |
| `memoffset` | `0.9.1` | `MIT` | https://github.com/Gilnaa/memoffset |
| `miniz_oxide` | `0.8.9` | `MIT OR Zlib OR Apache-2.0` | https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide |
| `miniz_oxide` | `0.9.1` | `MIT OR Zlib OR Apache-2.0` | https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide |
| `moxcms` | `0.8.2` | `BSD-3-Clause OR Apache-2.0` | https://github.com/awxkee/moxcms.git |
| `naga` | `30.0.2` | `MIT OR Apache-2.0` | https://github.com/gfx-rs/wgpu |
| `naga-types` | `30.0.2` | `MIT OR Apache-2.0` | https://github.com/gfx-rs/wgpu |
| `ndk` | `0.9.0` | `MIT OR Apache-2.0` | https://github.com/rust-mobile/ndk |
| `ndk-context` | `0.1.1` | `MIT OR Apache-2.0` | https://github.com/rust-windowing/android-ndk-rs |
| `ndk-sys` | `0.6.0+11769913` | `MIT OR Apache-2.0` | https://github.com/rust-mobile/ndk |
| `nix` | `0.32.0` | `MIT` | https://github.com/nix-rust/nix |
| `nohash-hasher` | `0.2.0` | `Apache-2.0 OR MIT` | https://github.com/paritytech/nohash-hasher |
| `nom` | `8.0.0` | `MIT` | https://github.com/rust-bakery/nom |
| `num-traits` | `0.2.19` | `MIT OR Apache-2.0` | https://github.com/rust-num/num-traits |
| `num_enum` | `0.7.6` | `BSD-3-Clause OR MIT OR Apache-2.0` | https://github.com/illicitonion/num_enum |
| `num_enum_derive` | `0.7.6` | `BSD-3-Clause OR MIT OR Apache-2.0` | https://github.com/illicitonion/num_enum |
| `objc-sys` | `0.3.5` | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2` | `0.5.3` | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2` | `0.6.5` | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-app-kit` | `0.2.2` | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-app-kit` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |
| `objc2-cloud-kit` | `0.2.2` | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-contacts` | `0.2.2` | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-core-data` | `0.2.2` | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-core-foundation` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |
| `objc2-core-graphics` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |
| `objc2-core-image` | `0.2.2` | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-core-location` | `0.2.2` | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-core-text` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |
| `objc2-encode` | `4.1.0` | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-foundation` | `0.2.2` | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-foundation` | `0.3.2` | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-io-surface` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |
| `objc2-link-presentation` | `0.2.2` | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-metal` | `0.2.2` | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-metal` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |
| `objc2-quartz-core` | `0.2.2` | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-quartz-core` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |
| `objc2-symbols` | `0.2.2` | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-ui-kit` | `0.2.2` | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-ui-kit` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |
| `objc2-uniform-type-identifiers` | `0.2.2` | `MIT` | https://github.com/madsmtm/objc2 |
| `objc2-uniform-type-identifiers` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | https://github.com/madsmtm/objc2 |
| `objc2-user-notifications` | `0.2.2` | `MIT` | https://github.com/madsmtm/objc2 |
| `once_cell` | `1.21.4` | `MIT OR Apache-2.0` | https://github.com/matklad/once_cell |
| `open` | `5.4.5` | `MIT` | https://github.com/Byron/open-rs |
| `orbclient` | `0.3.55` | `MIT` | https://gitlab.redox-os.org/redox-os/orbclient |
| `ordered-float` | `5.5.1` | `MIT` | https://github.com/reem/rust-ordered-float |
| `ordered-stream` | `0.2.1` | `MIT OR Apache-2.0` | https://github.com/z-galaxy/ordered-stream |
| `os_pipe` | `1.2.4` | `MIT` | https://github.com/oconnor663/os_pipe.rs |
| `owned_ttf_parser` | `0.25.3` | `Apache-2.0` | https://github.com/alexheretic/owned-ttf-parser |
| `parking` | `2.2.1` | `Apache-2.0 OR MIT` | https://github.com/smol-rs/parking |
| `parking_lot` | `0.12.5` | `MIT OR Apache-2.0` | https://github.com/Amanieu/parking_lot |
| `parking_lot_core` | `0.9.12` | `MIT OR Apache-2.0` | https://github.com/Amanieu/parking_lot |
| `parlance` | `0.1.2` | `Apache-2.0 OR MIT` | https://github.com/linebender/parley |
| `peniko` | `0.6.1` | `Apache-2.0 OR MIT` | https://github.com/linebender/peniko |
| `percent-encoding` | `2.3.2` | `MIT OR Apache-2.0` | https://github.com/servo/rust-url/ |
| `petgraph` | `0.8.3` | `MIT OR Apache-2.0` | https://github.com/petgraph/petgraph |
| `phf` | `0.14.0` | `MIT` | https://github.com/rust-phf/rust-phf |
| `phf_generator` | `0.14.0` | `MIT` | https://github.com/rust-phf/rust-phf |
| `phf_macros` | `0.14.0` | `MIT` | https://github.com/rust-phf/rust-phf |
| `phf_shared` | `0.14.0` | `MIT` | https://github.com/rust-phf/rust-phf |
| `pin-project` | `1.2.0` | `Apache-2.0 OR MIT` | https://github.com/taiki-e/pin-project |
| `pin-project-internal` | `1.2.0` | `Apache-2.0 OR MIT` | https://github.com/taiki-e/pin-project |
| `pin-project-lite` | `0.2.19` | `Apache-2.0 OR MIT` | https://github.com/taiki-e/pin-project-lite |
| `piper` | `0.2.5` | `MIT OR Apache-2.0` | https://github.com/smol-rs/piper |
| `pkg-config` | `0.3.34` | `MIT OR Apache-2.0` | https://github.com/rust-lang/pkg-config-rs |
| `plain` | `0.2.3` | `MIT/Apache-2.0` | https://github.com/randomites/plain |
| `png` | `0.18.1` | `MIT OR Apache-2.0` | https://github.com/image-rs/image-png |
| `poll-promise` | `0.3.0` | `MIT OR Apache-2.0` | https://github.com/EmbarkStudios/poll-promise |
| `polling` | `3.12.0` | `Apache-2.0 OR MIT` | https://github.com/smol-rs/polling |
| `pollster` | `1.0.3` | `MIT OR Apache-2.0` | https://github.com/zesterer/pollster |
| `polycool` | `0.4.0` | `MIT OR Apache-2.0` | https://github.com/linebender/kurbo |
| `portable-atomic` | `1.15.0` | `Apache-2.0 OR MIT` | https://github.com/taiki-e/portable-atomic |
| `portable-atomic-util` | `0.2.8` | `Apache-2.0 OR MIT` | https://github.com/taiki-e/portable-atomic-util |
| `potential_utf` | `0.1.6` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `presser` | `0.3.1` | `MIT OR Apache-2.0` | https://github.com/EmbarkStudios/presser |
| `proc-macro-crate` | `3.5.0` | `MIT OR Apache-2.0` | https://github.com/bkchr/proc-macro-crate |
| `proc-macro2` | `1.0.107` | `MIT OR Apache-2.0` | https://github.com/dtolnay/proc-macro2 |
| `profiling` | `1.0.18` | `MIT OR Apache-2.0` | https://github.com/aclysma/profiling |
| `pxfm` | `0.2.2` | `BSD-3-Clause OR Apache-2.0` | https://github.com/awxkee/pxfm |
| `quick-error` | `2.0.1` | `MIT/Apache-2.0` | http://github.com/tailhook/quick-error |
| `quick-xml` | `0.41.0` | `MIT` | https://github.com/tafia/quick-xml |
| `quick-xml` | `0.42.0` | `MIT` | https://github.com/tafia/quick-xml |
| `quote` | `1.0.47` | `MIT OR Apache-2.0` | https://github.com/dtolnay/quote |
| `r-efi` | `7.2.0` | `MIT OR Apache-2.0 OR LGPL-2.1-or-later` | https://github.com/r-efi/r-efi |
| `range-alloc` | `0.1.5` | `MIT OR Apache-2.0` | https://github.com/gfx-rs/range-alloc |
| `raw-window-handle` | `0.6.2` | `MIT OR Apache-2.0 OR Zlib` | https://github.com/rust-windowing/raw-window-handle |
| `raw-window-metal` | `1.1.0` | `MIT OR Apache-2.0` | https://github.com/rust-windowing/raw-window-metal |
| `read-fonts` | `0.46.0` | `MIT OR Apache-2.0` | https://github.com/googlefonts/fontations |
| `redox_syscall` | `0.4.1` | `MIT` | https://gitlab.redox-os.org/redox-os/syscall |
| `redox_syscall` | `0.5.18` | `MIT` | https://gitlab.redox-os.org/redox-os/syscall |
| `redox_syscall` | `0.9.5` | `MIT` | https://gitlab.redox-os.org/redox-os/kernel |
| `renderdoc-sys` | `1.1.0` | `MIT OR Apache-2.0` | https://github.com/ebkalderon/renderdoc-rs |
| `rfd` | `0.18.0` | `MIT` | https://github.com/PolyMeilex/rfd |
| `ring` | `0.17.14` | `Apache-2.0 AND ISC` | https://github.com/briansmith/ring |
| `roxmltree` | `0.21.3` | `MIT OR Apache-2.0` | https://github.com/RazrFalcon/roxmltree |
| `rsqlite-vfs` | `0.2.0` | `MIT` | https://github.com/Spxg/sqlite-wasm-rs |
| `rusqlite` | `0.43.0` | `MIT` | https://github.com/rusqlite/rusqlite |
| `rustc-hash` | `1.1.0` | `Apache-2.0/MIT` | https://github.com/rust-lang-nursery/rustc-hash |
| `rustc-hash` | `2.1.5` | `Apache-2.0 OR MIT` | https://github.com/rust-lang/rustc-hash |
| `rustc_version` | `0.4.1` | `MIT OR Apache-2.0` | https://github.com/djc/rustc-version-rs |
| `rustix` | `0.38.44` | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | https://github.com/bytecodealliance/rustix |
| `rustix` | `1.1.6` | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | https://github.com/bytecodealliance/rustix |
| `rustls` | `0.23.49` | `Apache-2.0 OR ISC OR MIT` | https://github.com/rustls/rustls |
| `rustls-pki-types` | `1.16.0` | `MIT OR Apache-2.0` | https://github.com/rustls/pki-types |
| `rustls-webpki` | `0.103.17` | `ISC` | https://github.com/rustls/webpki |
| `rustversion` | `1.0.23` | `MIT OR Apache-2.0` | https://github.com/dtolnay/rustversion |
| `scoped-tls` | `1.0.1` | `MIT/Apache-2.0` | https://github.com/alexcrichton/scoped-tls |
| `scopeguard` | `1.2.0` | `MIT OR Apache-2.0` | https://github.com/bluss/scopeguard |
| `sctk-adwaita` | `0.10.1` | `MIT` | https://github.com/PolyMeilex/sctk-adwaita |
| `self_cell` | `1.3.0` | `Apache-2.0 OR GPL-2.0-only` | https://github.com/Voultapher/self_cell |
| `semver` | `1.0.28` | `MIT OR Apache-2.0` | https://github.com/dtolnay/semver |
| `send_wrapper` | `0.6.0` | `MIT/Apache-2.0` | https://github.com/thk1/send_wrapper |
| `serde` | `1.0.230` | `MIT OR Apache-2.0` | https://github.com/serde-rs/serde |
| `serde_core` | `1.0.230` | `MIT OR Apache-2.0` | https://github.com/serde-rs/serde |
| `serde_derive` | `1.0.230` | `MIT OR Apache-2.0` | https://github.com/serde-rs/serde |
| `serde_json` | `1.0.157` | `MIT OR Apache-2.0` | https://github.com/serde-rs/json |
| `serde_repr` | `0.1.21` | `MIT OR Apache-2.0` | https://github.com/dtolnay/serde-repr |
| `shlex` | `2.0.1` | `MIT OR Apache-2.0` | https://github.com/comex/rust-shlex |
| `signal-hook-registry` | `1.4.9` | `MIT OR Apache-2.0` | https://github.com/vorner/signal-hook |
| `simd-adler32` | `0.3.10` | `MIT` | https://github.com/mcountryman/simd-adler32 |
| `simd_cesu8` | `1.2.1` | `Apache-2.0 OR MIT` | https://github.com/seancroach/simd_cesu8 |
| `simdutf8` | `0.1.5` | `MIT OR Apache-2.0` | https://github.com/rusticstuff/simdutf8 |
| `siphasher` | `1.0.5` | `MIT OR Apache-2.0` | https://github.com/jedisct1/rust-siphash |
| `skrifa` | `0.49.0` | `MIT OR Apache-2.0` | https://github.com/googlefonts/fontations |
| `slab` | `0.4.12` | `MIT` | https://github.com/tokio-rs/slab |
| `slotmap` | `1.1.1` | `Zlib` | https://github.com/orlp/slotmap |
| `smallvec` | `1.16.7` | `MIT OR Apache-2.0` | https://github.com/smallvec/smallvec |
| `smithay-client-toolkit` | `0.19.2` | `MIT` | https://github.com/smithay/client-toolkit |
| `smithay-client-toolkit` | `0.20.0` | `MIT` | https://github.com/smithay/client-toolkit |
| `smithay-clipboard` | `0.7.3` | `MIT` | https://github.com/smithay/smithay-clipboard |
| `smol_str` | `0.2.2` | `MIT OR Apache-2.0` | https://github.com/rust-analyzer/smol_str |
| `spirv` | `0.4.0+sdk-1.4.341.0` | `Apache-2.0` | https://github.com/gfx-rs/rspirv |
| `sqlite-wasm-rs` | `0.6.3` | `MIT` | https://github.com/Spxg/sqlite-wasm-rs |
| `stable_deref_trait` | `1.2.1` | `MIT OR Apache-2.0` | https://github.com/storyyeller/stable_deref_trait |
| `static_assertions` | `1.1.0` | `MIT OR Apache-2.0` | https://github.com/nvzqz/static-assertions-rs |
| `strict-num` | `0.1.1` | `MIT` | https://github.com/RazrFalcon/strict-num |
| `subtle` | `2.6.1` | `BSD-3-Clause` | https://github.com/dalek-cryptography/subtle |
| `syn` | `2.0.119` | `MIT OR Apache-2.0` | https://github.com/dtolnay/syn |
| `syn` | `3.0.10` | `MIT OR Apache-2.0` | https://github.com/dtolnay/syn |
| `synstructure` | `0.14.0` | `MIT` | https://github.com/mystor/synstructure |
| `sys-locale` | `0.3.2` | `MIT OR Apache-2.0` | https://github.com/1Password/sys-locale |
| `tempfile` | `3.27.0` | `MIT OR Apache-2.0` | https://github.com/Stebalien/tempfile |
| `termcolor` | `1.4.1` | `Unlicense OR MIT` | https://github.com/BurntSushi/termcolor |
| `thiserror` | `1.0.69` | `MIT OR Apache-2.0` | https://github.com/dtolnay/thiserror |
| `thiserror` | `2.0.21` | `MIT OR Apache-2.0` | https://github.com/dtolnay/thiserror |
| `thiserror-impl` | `1.0.69` | `MIT OR Apache-2.0` | https://github.com/dtolnay/thiserror |
| `thiserror-impl` | `2.0.21` | `MIT OR Apache-2.0` | https://github.com/dtolnay/thiserror |
| `tiff` | `0.11.3` | `MIT` | https://github.com/image-rs/image-tiff |
| `tiny-skia` | `0.11.4` | `BSD-3-Clause` | https://github.com/RazrFalcon/tiny-skia |
| `tiny-skia-path` | `0.11.4` | `BSD-3-Clause` | https://github.com/RazrFalcon/tiny-skia/tree/master/path |
| `tiny_http` | `0.12.0` | `MIT OR Apache-2.0` | https://github.com/tiny-http/tiny-http |
| `tinystr` | `0.8.5` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `tokio` | `1.55.0` | `MIT` | https://github.com/tokio-rs/tokio |
| `toml_datetime` | `1.1.3+spec-1.1.0` | `MIT OR Apache-2.0` | https://github.com/toml-rs/toml |
| `toml_edit` | `0.25.22+spec-1.1.0` | `MIT OR Apache-2.0` | https://github.com/toml-rs/toml |
| `toml_parser` | `1.1.7+spec-1.1.0` | `MIT OR Apache-2.0` | https://github.com/toml-rs/toml |
| `tracing` | `0.1.45` | `MIT` | https://github.com/tokio-rs/tracing |
| `tracing-attributes` | `0.1.32` | `MIT` | https://github.com/tokio-rs/tracing |
| `tracing-core` | `0.1.37` | `MIT` | https://github.com/tokio-rs/tracing |
| `tree_magic_mini` | `3.2.2` | `MIT` | https://github.com/mbrubeck/tree_magic/ |
| `ttf-parser` | `0.25.1` | `MIT OR Apache-2.0` | https://github.com/harfbuzz/ttf-parser |
| `type-map` | `0.5.1` | `MIT/Apache-2.0` | https://github.com/kardeiz/type-map |
| `typed-path` | `0.13.0` | `MIT OR Apache-2.0` | https://github.com/chipsenkbeil/typed-path |
| `uds_windows` | `1.2.1` | `MIT` | https://github.com/haraldh/rust_uds_windows |
| `unicode-general-category` | `1.1.0` | `Apache-2.0` | https://github.com/yeslogic/unicode-general-category |
| `unicode-ident` | `1.0.27` | `(MIT OR Apache-2.0) AND Unicode-3.0` | https://github.com/dtolnay/unicode-ident |
| `unicode-properties` | `0.1.5` | `(MIT OR Apache-2.0) AND Unicode-3.0` | https://github.com/unicode-rs/unicode-properties |
| `unicode-script` | `0.5.9` | `MIT OR Apache-2.0` | https://github.com/unicode-rs/unicode-script |
| `unicode-segmentation` | `1.14.0` | `MIT OR Apache-2.0` | https://github.com/unicode-rs/unicode-segmentation |
| `unicode-width` | `0.2.3` | `MIT OR Apache-2.0` | https://github.com/unicode-rs/unicode-width |
| `untrusted` | `0.9.0` | `ISC` | https://github.com/briansmith/untrusted |
| `ureq` | `3.6.0` | `MIT OR Apache-2.0` | https://github.com/algesten/ureq |
| `ureq-proto` | `0.7.2` | `MIT OR Apache-2.0` | https://github.com/algesten/ureq-proto |
| `url` | `2.5.9` | `MIT OR Apache-2.0` | https://github.com/servo/rust-url |
| `utf8-zero` | `0.8.1` | `MIT OR Apache-2.0` | https://github.com/algesten/utf8-zero |
| `utf8_iter` | `1.1.0` | `Apache-2.0 OR MIT` | https://github.com/hsivonen/utf8_iter |
| `utf_types` | `1.0.0` | `Apache-2.0 OR MIT` | https://github.com/hsivonen/utf_types |
| `uuid` | `1.29.3` | `Apache-2.0 OR MIT` | https://github.com/uuid-rs/uuid |
| `vcpkg` | `0.2.15` | `MIT/Apache-2.0` | https://github.com/mcgoo/vcpkg-rs |
| `vello_common` | `0.4.0` | `Apache-2.0 OR MIT` | https://github.com/linebender/vello |
| `vello_cpu` | `0.4.0` | `Apache-2.0 OR MIT` | https://github.com/linebender/vello |
| `version_check` | `0.9.5` | `MIT/Apache-2.0` | https://github.com/SergioBenitez/version_check |
| `wasi` | `0.11.1+wasi-snapshot-preview1` | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | https://github.com/bytecodealliance/wasi |
| `wasm-bindgen` | `0.2.130` | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen |
| `wasm-bindgen-futures` | `0.4.80` | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/futures |
| `wasm-bindgen-macro` | `0.2.130` | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/macro |
| `wasm-bindgen-macro-support` | `0.2.130` | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen/tree/main/crates/macro-support |
| `wasm-bindgen-shared` | `0.2.130` | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/shared |
| `wayland-backend` | `0.3.17` | `MIT` | https://github.com/smithay/wayland-rs |
| `wayland-client` | `0.31.15` | `MIT` | https://github.com/smithay/wayland-rs |
| `wayland-csd-frame` | `0.3.0` | `MIT` | https://github.com/rust-windowing/wayland-csd-frame |
| `wayland-cursor` | `0.31.14` | `MIT` | https://github.com/smithay/wayland-rs |
| `wayland-protocols` | `0.32.13` | `MIT` | https://github.com/smithay/wayland-rs |
| `wayland-protocols-experimental` | `20250721.0.1` | `MIT` | https://github.com/smithay/wayland-rs |
| `wayland-protocols-misc` | `0.3.12` | `MIT` | https://github.com/smithay/wayland-rs |
| `wayland-protocols-plasma` | `0.3.12` | `MIT` | https://github.com/smithay/wayland-rs |
| `wayland-protocols-wlr` | `0.3.12` | `MIT` | https://github.com/smithay/wayland-rs |
| `wayland-scanner` | `0.31.11` | `MIT` | https://github.com/smithay/wayland-rs |
| `wayland-sys` | `0.31.11` | `MIT` | https://github.com/smithay/wayland-rs |
| `web-sys` | `0.3.107` | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/web-sys |
| `web-time` | `1.1.0` | `MIT OR Apache-2.0` | https://github.com/daxpedda/web-time |
| `webbrowser` | `1.2.8` | `MIT OR Apache-2.0` | https://github.com/amodm/webbrowser-rs |
| `webpki-roots` | `1.0.12` | `CDLA-Permissive-2.0` | https://github.com/rustls/webpki-roots |
| `weezl` | `0.1.12` | `MIT OR Apache-2.0` | https://github.com/image-rs/weezl |
| `wgpu` | `30.0.2` | `MIT OR Apache-2.0` | https://github.com/gfx-rs/wgpu |
| `wgpu-core` | `30.0.2` | `MIT OR Apache-2.0` | https://github.com/gfx-rs/wgpu |
| `wgpu-core-deps-apple` | `30.0.2` | `MIT OR Apache-2.0` | https://github.com/gfx-rs/wgpu |
| `wgpu-core-deps-emscripten` | `30.0.2` | `MIT OR Apache-2.0` | https://github.com/gfx-rs/wgpu |
| `wgpu-core-deps-wasm` | `30.0.2` | `MIT OR Apache-2.0` | https://github.com/gfx-rs/wgpu |
| `wgpu-core-deps-windows-linux-android` | `30.0.2` | `MIT OR Apache-2.0` | https://github.com/gfx-rs/wgpu |
| `wgpu-hal` | `30.0.2` | `MIT OR Apache-2.0` | https://github.com/gfx-rs/wgpu |
| `wgpu-naga-bridge` | `30.0.2` | `MIT OR Apache-2.0` | https://github.com/gfx-rs/wgpu |
| `wgpu-types` | `30.0.2` | `MIT OR Apache-2.0` | https://github.com/gfx-rs/wgpu |
| `winapi-util` | `0.1.11` | `Unlicense OR MIT` | https://github.com/BurntSushi/winapi-util |
| `windows` | `0.62.2` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-collections` | `0.3.2` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-core` | `0.62.2` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-future` | `0.3.2` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-implement` | `0.60.2` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-interface` | `0.59.3` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-link` | `0.100.0` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-link` | `0.101.0` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-link` | `0.2.1` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-numerics` | `0.3.1` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-result` | `0.4.1` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-strings` | `0.5.1` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-sys` | `0.101.0` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-sys` | `0.52.0` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-sys` | `0.59.0` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-sys` | `0.61.2` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-targets` | `0.52.6` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows-threading` | `0.2.1` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows_aarch64_gnullvm` | `0.52.6` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows_aarch64_msvc` | `0.52.6` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows_i686_gnu` | `0.52.6` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows_i686_gnullvm` | `0.52.6` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows_i686_msvc` | `0.52.6` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows_x86_64_gnu` | `0.52.6` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows_x86_64_gnullvm` | `0.52.6` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `windows_x86_64_msvc` | `0.52.6` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs |
| `winit` | `0.30.13` | `Apache-2.0` | https://github.com/rust-windowing/winit |
| `winnow` | `1.0.5` | `MIT` | https://github.com/winnow-rs/winnow |
| `wl-clipboard-rs` | `0.9.5` | `MIT OR Apache-2.0` | https://github.com/YaLTeR/wl-clipboard-rs |
| `writeable` | `0.6.4` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `x11-dl` | `2.21.0` | `MIT` | https://github.com/AltF02/x11-rs.git |
| `x11rb` | `0.13.2` | `MIT OR Apache-2.0` | https://github.com/psychon/x11rb |
| `x11rb-protocol` | `0.13.2` | `MIT OR Apache-2.0` | https://github.com/psychon/x11rb |
| `xcursor` | `0.3.12` | `MIT` | https://github.com/esposm03/xcursor-rs |
| `xkbcommon-dl` | `0.4.2` | `MIT` | https://github.com/rust-windowing/xkbcommon-dl |
| `xkeysym` | `0.2.1` | `MIT OR Apache-2.0 OR Zlib` | https://github.com/notgull/xkeysym |
| `xml-rs` | `0.8.29` | `MIT` | https://github.com/kornelski/xml-rs |
| `yeslogic-fontconfig-sys` | `6.0.2` | `MIT` | https://github.com/yeslogic/fontconfig-rs |
| `yoke` | `0.8.4` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `yoke-derive` | `0.8.4` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `zbus` | `5.19.0` | `MIT` | https://github.com/z-galaxy/zbus/ |
| `zbus-lockstep` | `0.5.2` | `MIT` | https://github.com/luukvanderduim/zbus-lockstep |
| `zbus-lockstep-macros` | `0.5.2` | `MIT` | https://github.com/luukvanderduim/zbus-lockstep |
| `zbus_macros` | `5.19.0` | `MIT` | https://github.com/z-galaxy/zbus/ |
| `zbus_names` | `4.3.5` | `MIT` | https://github.com/z-galaxy/zbus/ |
| `zbus_xml` | `5.2.1` | `MIT` | https://github.com/z-galaxy/zbus/ |
| `zcheapstr` | `1.4.0` | `MIT` | https://github.com/z-galaxy/zcheapstr/ |
| `zerocopy` | `0.8.66` | `BSD-2-Clause OR Apache-2.0 OR MIT` | https://github.com/google/zerocopy |
| `zerocopy-derive` | `0.8.66` | `BSD-2-Clause OR Apache-2.0 OR MIT` | https://github.com/google/zerocopy |
| `zerofrom` | `0.1.8` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `zerofrom-derive` | `0.1.8` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `zeroize` | `1.9.2` | `Apache-2.0 OR MIT` | https://github.com/RustCrypto/utils |
| `zeroize_derive` | `1.5.0` | `Apache-2.0 OR MIT` | https://github.com/RustCrypto/utils |
| `zerotrie` | `0.2.5` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `zerovec` | `0.11.9` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `zerovec-derive` | `0.11.7` | `Unicode-3.0` | https://github.com/unicode-org/icu4x |
| `zip` | `9.10.0` | `MIT` | https://github.com/zip-rs/zip2 |
| `zlib-rs` | `0.6.10` | `Zlib` | https://github.com/trifectatechfoundation/zlib-rs |
| `zmij` | `1.0.23` | `MIT` | https://github.com/dtolnay/zmij |
| `zopfli` | `0.8.4` | `Apache-2.0` | https://github.com/zopfli-rs/zopfli |
| `zune-core` | `0.5.5` | `MIT OR Apache-2.0 OR Zlib` | https://github.com/etemesi254/zune-image |
| `zune-jpeg` | `0.5.17` | `MIT OR Apache-2.0 OR Zlib` | https://github.com/etemesi254/zune-image/tree/dev/crates/zune-jpeg |
| `zvariant` | `5.15.1` | `MIT` | https://github.com/z-galaxy/zbus/ |
| `zvariant_derive` | `5.15.1` | `MIT` | https://github.com/z-galaxy/zbus/ |
| `zvariant_utils` | `4.2.0` | `MIT` | https://github.com/z-galaxy/zbus/ |

## 6. License Reference Links

Full official texts for the SPDX licenses referenced above are available at:

- **0BSD** (BSD Zero Clause License): https://spdx.org/licenses/0BSD.html
- **Apache-2.0** (Apache License 2.0): https://spdx.org/licenses/Apache-2.0.html
- **BSD-2-Clause** (BSD 2-Clause "Simplified" License): https://spdx.org/licenses/BSD-2-Clause.html
- **BSD-3-Clause** (BSD 3-Clause "New" or "Revised" License): https://spdx.org/licenses/BSD-3-Clause.html
- **BSL-1.0** (Boost Software License 1.0): https://spdx.org/licenses/BSL-1.0.html
- **CC0-1.0** (Creative Commons Zero v1.0 Universal): https://spdx.org/licenses/CC0-1.0.html
- **CDLA-Permissive-2.0** (Community Data License Agreement Permissive 2.0): https://spdx.org/licenses/CDLA-Permissive-2.0.html
- **ISC** (ISC License): https://spdx.org/licenses/ISC.html
- **MIT** (MIT License): https://spdx.org/licenses/MIT.html
- **OFL-1.1** (SIL Open Font License 1.1): https://spdx.org/licenses/OFL-1.1.html
- **Ubuntu-font-1.0** (Ubuntu Font Licence v1.0): https://spdx.org/licenses/Ubuntu-font-1.0.html
- **Unicode-3.0** (Unicode License v3): https://spdx.org/licenses/Unicode-3.0.html
- **Unlicense** (The Unlicense): https://spdx.org/licenses/Unlicense.html
- **Zlib** (zlib License): https://spdx.org/licenses/Zlib.html

---

*To refresh this document after updating `Cargo.toml` or `Cargo.lock`, run `cargo metadata --format-version 1 --locked` and update the tables above accordingly.*
