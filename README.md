# Image-Vault

Image-Vault is a local terminal image library, viewer, and simple editor. Imports are copied into a date-based folder. The original source files are left in place. Metadata lives in SQLite, separate from the image files.

Rendering uses [ratatui-image](https://github.com/ratatui/ratatui-image). At startup the app queries the terminal for Kitty, Sixel, or iTerm2. If none is available, it uses Unicode half-blocks. That fallback is covered by `tests/formats.rs`. This workspace was not used to exercise Kitty, Sixel, or iTerm2 live, and it was not run on Windows or Linux.

## Install and run

A current stable Rust toolchain is enough. There are no extra system image libraries.

```bash
cargo build --release
cargo run --release
```

The library root defaults to the OS application data directory for `image-vault`. Pass a directory to use another root:

```bash
cargo run --release -- /path/to/library-root
```

```text
<library-root>/
  vault.db
  images/YYYY/MM/DD/<unique filename>
```

`content_hashes` in `vault.db` records SHA-256 of imported files. Importing the same bytes again is skipped. A decode failure deletes the copy that was just written and leaves the source file alone. Exports and conversions write under the output directory (default `~/Downloads/image-vault-export`) and add `-2`, `-3`, … if the name already exists. They do not replace library originals.

## Formats

These formats were encoded and opened again in `cargo test` on this machine: PNG, JPEG, GIF, BMP, WebP, TIFF, and ICO (16×16).

JPEG export has a quality setting (1–100). JPEG has no alpha channel; PNG conversion keeps a fully transparent pixel (tested).

Not supported: HEIC/HEIF, AVIF, JPEG XL, RAW camera files, and animated WebP/GIF playback. EXIF is read when present (JPEG/TIFF). It is not written back.

## Controls

| Area | Keys |
| --- | --- |
| Global | `1` `2` `3` or `Tab` switch areas, `q` quit |
| Library | `i` queue import path or folder, `/` search, `f` favorites, `x` batch select, `e` export original, `Shift+F` favorite, `Shift+N` rename, `Shift+C` collection, `Del` delete, `Enter` open viewer |
| Viewer | `←` `→` or `n` `p` move, `z` `x` `0` zoom, `a` apply pixel resize, `r` rotate, `H` `V` flip, `c` crop, `e` erase, `h` `j` `k` `l` resize region, `Shift` moves region, `Enter` apply, `u` `y` undo/redo, `P` resize preview, `s` export edit |
| Convert | `f` format, `[` `]` JPEG quality, `d` output directory, `Enter` convert |

Mouse: click the top bar to change area, click a library row to select it, scroll the library list.

The editor side panel shows the active protocol (`Halfblocks`, `Kitty`, `Sixel`, or `Iterm2`).

## Checks

```bash
cargo fmt --check
cargo check
cargo test
cargo clippy -- -D warnings
```

## License

MIT OR Apache-2.0 (`LICENSE`).
