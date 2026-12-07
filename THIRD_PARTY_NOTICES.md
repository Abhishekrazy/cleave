# Third-party notices

Cleave is licensed under GPL-3.0-or-later. It depends on the following Rust
crates; each retains its own license. See `Cargo.lock` for the exact resolved
dependency set and its license metadata.

## Direct dependencies

| Crate | License | Use |
| --- | --- | --- |
| `gpui` | Apache-2.0 | GPU-accelerated UI framework by Zed Industries |
| `serde`, `serde_json` | MIT OR Apache-2.0 | GitHub REST payloads, settings |
| `ureq` | MIT OR Apache-2.0 | HTTPS client for the GitHub API |
| `rfd` | MIT | Native file and folder pickers |

## Transitive dependencies

GPUI pulls in a set of Apache-2.0/MIT-licensed crates (blade, lyon, taffy,
cosmic-text, resvg, image, and others) plus platform bindings for Windows. The
GitHub client uses rustls and webpki-roots for TLS.

Where a dependency is Apache-2.0, its NOTICE requirements are satisfied by
preserving the package metadata and this notice. No third-party source code was
copied into Cleave.

## Fonts

Cleave asks the operating system for `Segoe UI` and `Cascadia Mono`. It does not
bundle fonts. If a family is unavailable, the platform font stack substitutes
another face.
