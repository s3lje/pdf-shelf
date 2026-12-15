# PDF Shelf

A "Netflix for PDFs" for macOS, written in Rust. It scans a folder for PDFs, renders the first page of each as a cover, and shows your library as horizontal rows grouped by category. You can search, edit metadata, and open a book with one click.

## Features

- Recursive folder scan for `.pdf` files
- Cover images rendered from page 1 with pdfium
- Title and author read from PDF metadata when available
- Editable title, author, publisher and category (right-click a cover)
- Netflix-style rows per category, plus a category sidebar
- Search by title or author
- Background indexing with a progress bar, so the UI never blocks
- Rescan button, which also removes books whose files are gone
- SQLite library, so your edits survive rescans

## Stack

| Concern | Crate |
|---|---|
| UI | `eframe` / `egui` / `egui_extras` |
| PDF rendering and metadata | `pdfium-render` |
| Storage | `rusqlite` (bundled SQLite) |
| Folder walking | `walkdir` |
| App data paths | `directories` |
| Errors | `anyhow` |

## Setup

### 1. Install Rust

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

### 2. Get the pdfium library

pdfium is not downloaded by cargo. Fetch it once from the project root (use `x64` instead of `arm64` on Intel Macs; check with `uname -m`):

```bash
mkdir -p lib && cd lib
curl -L -o pdfium.tgz https://github.com/bblanchon/pdfium-binaries/releases/latest/download/pdfium-mac-arm64.tgz
tar -xzf pdfium.tgz
cp lib/libpdfium.dylib .
cd ..
```

If macOS blocks the library as unverified:

```bash
xattr -d com.apple.quarantine lib/libpdfium.dylib
```

The `lib/` folder is git-ignored.

### 3. Run

```bash
cargo run --release -- /path/to/your/pdf/folder
```

## Project layout

```
src/
  main.rs      entry point, opens the DB and launches the window
  app.rs       egui UI: rows, sidebar, search, edit dialog
  db.rs        SQLite schema and queries
  pdf.rs       pdfium wrapper: cover rendering and metadata
  scanner.rs   recursive PDF discovery
  indexer.rs   background thread: scan, cleanup, covers, metadata
```

## Where data lives

The library database and cover images are stored in the macOS app data directory for `pdf-shelf`, usually `~/Library/Application Support/pdf-shelf/`:

- `library.db`: the SQLite database
- `covers/<id>.png`: rendered covers

Deleting this folder resets the library.

## Design notes

- **Threading:** pdfium and the indexer's SQLite connection live entirely in the indexer thread. The UI thread has its own connection. The indexer reports back over an `mpsc` channel and asks egui to repaint.
- **User edits are kept:** books are inserted with `INSERT OR IGNORE`, and PDF metadata is only applied when a cover is first generated, so rescans don't overwrite your changes.
- **Safe cleanup:** missing files are only removed if the scan root is reachable, so an unplugged external drive won't wipe your library.
- **egui versions:** egui's API changes often between releases. If you update dependencies and the UI stops compiling, check the egui changelog first.

## TODO

### Done

- [x] Project setup and git history
- [x] Recursive PDF scanner
- [x] SQLite library with title, author, publisher, category
- [x] Cover rendering and metadata extraction with pdfium
- [x] Cover grid UI with search
- [x] Category sidebar and filtering
- [x] Edit metadata dialog
- [x] Netflix-style rows per category
- [x] Background indexing with progress bar
- [x] Rescan button and removal of missing files

### Next

- [ ] **In-app reader:** render pages with pdfium into textures, with next/previous, zoom and keyboard shortcuts
- [ ] Remember last page per book (`last_page` column) and resume where you left off
- [ ] **Folder picker:** choose the library folder with `rfd` instead of a CLI argument
- [ ] Support multiple library folders, with the list stored in a settings table
- [ ] **Package as a `.app`** with `cargo-bundle`, with `libpdfium.dylib` in `Contents/Frameworks` and the library path updated to match

### Later

- [ ] Favorites and a "Continue reading" row
- [ ] Reading progress bar on each cover
- [ ] Sort options (title, author, date added, last opened)
- [ ] Category suggestions and autocomplete in the edit dialog
- [ ] Open Library / ISBN lookup to fill in publisher automatically
- [ ] Full-text search across PDF contents
- [ ] Publisher and author filters in the sidebar
- [ ] Custom cover override (pick any image)
- [ ] Thumbnail caching at multiple sizes for faster scrolling on large libraries
- [ ] Watch folders for changes instead of manual rescan
- [ ] Show indexing errors in the UI instead of only printing to stderr
- [ ] Handle password-protected PDFs gracefully
- [ ] Unit tests for the scanner and database layer
- [ ] App icon and window title polish

## Commit history convention

Small, staged commits, for example:

```
init project
scan folder for pdfs
add sqlite library
render covers with pdfium
netflix-style grid UI
category sidebar
edit metadata dialog
netflix rows by category
background indexing
rescan and remove missing files
```
