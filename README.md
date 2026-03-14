# Treepane

A fast, dual-panel terminal file viewer written in Rust — inspired by text-based utilities from the 80s (XTree Gold / Norton Commander).
The entire app lives in a single ~550-line `src/main.rs`.

It's faster than Midnight Commander and Nautilus, where you always have to navigate into and out of files and wait for an associated editor to open / close. Skip those steps.

It's a fast preview for text files.

![Screenshot of twopane](thumbnail.png)

## What it does
- **Left panel**: file tree with recursive directory scanning (up to depth 3)
- **Right panel**: file content preview — text with wrapping/scrolling, hex dump, or images via the Kitty terminal graphics protocol
- Vim-style navigation (hjkl), Tab to switch focus, F4 to toggle hex view

## Key data structures
- `App` struct holds the file list, selection state, content buffer, raw bytes, scroll position, and an LRU image cache
- `Focus` enum tracks which panel has keyboard focus (Tree vs. Content)

## Dependencies
| Crate | Purpose |
|---|---|
| `ratatui` | TUI rendering framework |
| `crossterm` | Terminal raw mode + events |
| `image` | Image decoding/scaling |
| `base64` | Kitty protocol image encoding |

## Build & release
- `build.sh` uses Docker + cargo caching for local builds
- GitHub Actions (`.github/workflows/release.yml`) publishes static binaries for Linux (musl), macOS (x86_64 + aarch64), and Windows on version tags

## Bootnotes -- `rust:latest` Docker image needs cargo dependency caching

Naive use of the `rust:latest` Docker image causes `cargo` to download 
source dependencies repeatedly.

It is imperative to bind-mount a cache folder for the build process. 
This is taken care by the build script.

```
$ ./build.sh
    Updating crates.io index
  Downloaded bitflags v1.3.2
  Downloaded bit-set v0.5.3
  Downloaded atomic v0.6.1

  ... 140 crates later ...

  Downloaded foldhash v0.2.0
  Downloaded deltae v0.3.2
  Downloaded linux-raw-sys v0.11.0
  Downloaded 146 crates (13.5MiB) in 0.51s (largest was `linux-raw-sys` at 2.5MiB)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.14s
[3.577s] --> [0]

$ ./build.sh
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.10s
[0.513s] --> [0]
```
