# Image-Vault

Image-Vault is a local terminal image library, viewer, and simple editor. Imports are copied into a date-based folder. The original source files are left in place. Metadata lives in SQLite, separate from the image files.

Rendering uses [ratatui-image](https://github.com/ratatui/ratatui-image). At startup the app asks the terminal which graphics protocol it answers (Kitty, Sixel, or iTerm2) and how many pixels one cell is. If the terminal does not answer, it falls back to the environment and then to Unicode half-blocks. `--graphics auto|kitty|iterm2|sixel|halfblocks` overrides the choice. Kitty was exercised against a live terminal (a Rio-based terminal on macOS) and half-blocks through a headless terminal emulator. Sixel and iTerm2 were not exercised live, and the app was not run on Windows or Linux.

Kitty terminals reply to every image they receive. The app adds `q=2` to its Kitty commands (through `forge_ui::QuietKitty`) so those replies are not read as key presses.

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

Zoom is relative to fit (100% shows the whole picture). Not supported: HEIC/HEIF, AVIF, JPEG XL, RAW camera files, and animated WebP/GIF playback. EXIF is read when present (JPEG/TIFF). It is not written back.

## Controls

Everything has a button. The toolbar changes with the screen.

| Area | Mouse | Keys |
| --- | --- | --- |
| Global | click a tab | `1` `2` `3` or `Tab` switch screens, `q` quit |
| Library | click a thumbnail or row to select, double-click to open, click `[ ]` to check, click a collection chip to filter, wheel to scroll, drop files or folders to import | arrows, `PgUp` `PgDn`, `Home` `End` move; `i` import path, `/` search as you type, `f` favorites filter, `v` grid or list, `x` or `Space` check, `A` check all, `Enter` open, `F` favorite, `N` or `F2` rename, `C` add to collection, `e` export original, `Del` delete (asks first), `Esc` clear checks, search, or collection |
| Viewer | wheel zooms at the pointer, drag pans a zoomed picture, with Crop or Erase drag marks a region, wheel outside the picture changes image | `←` `→` or `n` `p` change image, `z` `x` `0` zoom and fit, `r` rotate, `H` `V` flip, `c` crop, `e` erase, `h` `j` `k` `l` size the region, `Shift` moves it, `Enter` apply, `a` resize (`50%`, `800`, or `800x600`), `u` `y` undo and redo, `s` save an edited copy, `Esc` back |
| Convert | click a format chip, click or drag the quality track | `f` format, `[` `]` quality, `d` output folder, `Enter` convert |

Commands act on the checked images, or on the highlighted one when none are checked. Deleting removes the library copy only after a confirmation. The picture shown in the viewer is a region of the edited image, so a marked crop or erase region is drawn on the picture before it is applied.

The Convert screen runs on the interface thread, so a large batch freezes the screen until it finishes.

## Checks

```bash
cargo fmt --check
cargo check
cargo test
cargo clippy -- -D warnings
```

## License

MIT OR Apache-2.0 (`LICENSE`).
