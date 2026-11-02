# Image-Vault

Image-Vault is a lightweight, cross-platform terminal image library, viewer, and simple editor written in Rust. It keeps a local copy of imported images, organizes them by date, and previews them using Kitty, Sixel, iTerm2, or Unicode half-block rendering.

## Build

Requires a recent stable Rust toolchain.

```bash
cargo build --release
```

## Run

Default library location: platform data dir (`image-vault` under the OS application data path).

```bash
cargo run --release
```

Optional custom library root:

```bash
cargo run --release -- /path/to/library-root
```

## Supported formats

Import, view, edit, and convert: **PNG, JPEG, GIF, WebP, BMP, TIFF, ICO**.

JPEG export supports quality adjustment. Transparency is preserved when the destination format allows it.

## Controls

| Area | Keys |
| --- | --- |
| Global | `Tab` / `1`–`3` switch areas, `q` quit |
| Library | `i` import path, `/` search, `f` favorites filter, `x` toggle batch selection, `o` viewer, `Shift+F` favorite, `Shift+N` rename, `Ctrl+D` delete |
| Viewer / Editor | `←`/`→` or `n`/`p` navigate, `r` rotate, `H`/`V` flip, `c`/`e` crop/erase tools, `h`/`j`/`k`/`l` adjust region, `Enter` apply, `u`/`y` undo/redo, `P` resize preview, `s` save export |
| Convert | `f` cycle format, `[`/`]` JPEG quality, `d` output directory, `Enter` convert (selected or all filtered) |

Mouse: click the tab row to switch areas.

## Library layout

```
<library-root>/
  vault.db          # metadata (SQLite)
  images/YYYY/MM/DD/…  # copied originals
```

## Development

```bash
cargo fmt --check
cargo check
cargo test
cargo clippy -- -D warnings
```

## License

MIT OR Apache-2.0 (see `LICENSE`).
