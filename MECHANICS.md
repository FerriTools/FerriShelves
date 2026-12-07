# Calibre Extracted Mechanics & Specifications

Extracted directly from `/usr/bin/calibre` (a 21-line Python launcher script calling `calibre.gui_launch.calibre`), its full Python source tree under `/usr/lib/calibre/calibre/`, `/usr/share/calibre/default_tweaks.py`, and `/usr/share/calibre/metadata_sqlite.sql` (Calibre `9.14.0`).

> **Deep Mode / Ghidra 12.2 Decompilation**: While `/usr/bin/calibre` is a plain-text Python 3 launcher script (682 bytes), Calibre's performance-critical SQLite extension (`sqlite_custom.so`) and PalmDOC/MOBI codec (`cPalmdoc.so`) are compiled x86_64 ELF shared libraries under `/usr/lib/calibre/calibre/plugins/`. Both binaries were opened via `core_target_open` and decompiled with Ghidra 12.2 (`native_function_pseudocode`); their exact verified rules, delimiters, and constants are recorded in Section 8 below and implemented in `FerriShelves`.

## 1. Entrypoint, Version & Supported Formats
- Entrypoint: `/usr/bin/calibre` -> `from calibre.gui_launch import calibre`
- Version: `9.14.0` (`calibre/constants.py::numeric_version = (9, 14, 0)`)
- Preferred text encoding: `utf-8` (`calibre/constants.py::preferred_encoding`)
- Supported formats: 62 extensions (`calibre/ebooks/__init__.py::BOOK_EXTENSIONS`)

## 2. Database Schema (`metadata.db`)
Source: `/usr/share/calibre/metadata_sqlite.sql`
- `books(id, title, sort, timestamp, pubdate, series_index REAL DEFAULT 1.0, author_sort, path, uuid, has_cover BOOL DEFAULT 0, last_modified)`
- `ratings(id, rating INTEGER CHECK(rating > -1 AND rating < 11), link)` — 0–10 integer scale (2 units = 1 star)
- `authors`, `tags`, `series`, `publishers`, `languages`, `comments`, `data`, `identifiers`, `custom_columns`, `annotations`, `annotations_fts` (FTS5), `last_read_positions`, `conversion_options`, `preferences`, `feeds`, `library_id`, and `books_*_link` junction tables.

## 3. Exact Sorting & Naming Formulas
Source: `/usr/lib/calibre/calibre/ebooks/metadata/__init__.py` and `/usr/share/calibre/default_tweaks.py`
- `author_to_author_sort(author)`:
  - `author_sort_copy_method = 'comma'`: if the author string already contains `,`, return verbatim.
  - `author_name_copywords`: corporate/group names (`Agency`, `Corporation`, `Company`, `Co.`, `Council`, `Committee`, `Inc.`, `Institute`, `National`, `Society`, `Club`, `Team`, `Software`, `Games`, etc.) are copied verbatim without inverting.
  - `author_name_prefixes`: `('Mr', 'Mrs', 'Ms', 'Dr', 'Prof')` stripped before surname inversion.
  - `author_name_suffixes`: `('Jr', 'Sr', 'Inc', 'Ph.D', 'Phd', 'MD', 'M.D', 'I', 'II', 'III', 'IV', 'Junior', 'Senior')` preserved after given names rather than treated as the surname.
- `title_sort(title)`:
  - `title_series_sorting = 'library_order'`
  - Strips matching surrounding quote pairs and moves leading articles from `per_language_title_sort_articles` (`A `, `The `, `An ` for `eng`; `El `, `La `, `Lo `, `Los `, `Las `, `Un `, `Una `, `Unos `, `Unas ` for `spa`) to the end after `", "`.

## 4. Exact Bookshelf Spine Width & Page Estimation Formulas
Source: `/usr/lib/calibre/calibre/gui2/library/bookshelf_view.py`
- `normalised_size(size_bytes)`:
  - `estimated_pages = size_bytes // 1500` (1500 bytes per estimated page)
  - `normalised = min(estimated_pages / 2000.0, 1.0)`
- `base_log(f, b=2.0)`:
  - `math.log(1 + clamp(f, 0, 1) * b, b + 1)`
- `width_from_pages(pages, num_of_pages_for_max_width=1500, logarithmic_factor=2)`:
  - `base_log(pages / 1500.0, 2.0)`
- `get_spine_width(...)`:
  - `min_spine_width + floor(clamp(f, 0, 1) * (max_spine_width - min_spine_width))`
- Font scaling bounds: `bookshelf_min_font_multiplier = 0.75`, `bookshelf_max_font_multiplier = 1.3` (`calibre/gui2/__init__.py`).

## 5. Exact Conversion Defaults
Source: `/usr/lib/calibre/calibre/ebooks/conversion/plumber.py`
- Page margins: `margin_top = 5.0 pt`, `margin_bottom = 5.0 pt`, `margin_left = 5.0 pt`, `margin_right = 5.0 pt`
- Minimum line height: `120.0%` (`1.20`)
- Paragraph indent size: `1.5 em`
- Table of Contents: `toc_threshold = 6`, `max_toc_links = 50`
- Chapter / page break XPath: `//*[name()='h1' or name()='h2']`

## 6. Cover & UI Geometry
Source: `/usr/lib/calibre/calibre/ebooks/covers.py` and `/usr/lib/calibre/calibre/gui2/__init__.py`
- Default generated cover dimensions: `1200 × 1600 px` (aspect ratio `0.75`)
- Title / subtitle / footer cover font sizes: `120 px` / `80 px` / `80 px`
- Tag browser: `tags_browser_collapse_at = 100`, `tags_browser_collapse_fl_at = 5`, `tag_browser_show_counts = true`, `row_numbers_in_book_list = true`
- Standard keyboard shortcuts: `A`, `E`, `C`, `V`, `D`, `S`, `T`, `K`, `P`, `O`, `Q`, `B`, `F`, `G`, `Del`, `Ctrl+M`, `Ctrl+P`, `Ctrl+/`, `Ctrl+Shift+N`, `F3`/`N` (`calibre/gui2/actions/*.py`).

## 7. Solid Dark / SliceCraft Visual Language Adaptation (Requested by User)
- Native Rust (`eframe`/`egui`) studio UI: `5 px` corner radius, `1 px` hairline borders (`#2A3242`), deep slate canvas `#101319`, docked panels `#161A22`, elevated surfaces `#1C212C`, electric blue primary accent `#2F7CF6`, deep blue Start rail `#154672`, plus Solid Light Mode toggle.

## 8. Deep-Mode Native Decompilation (Ghidra 12.2)

### 8.1 `sqlite_custom.so` (`/usr/lib/calibre/calibre/plugins/sqlite_custom.so`)
- SHA-256: `f0560af59aec91892be934c9ba8b7d45403d9837f9887de6547f873027603e61`
- `sqlite3_extension_init` — ELF `0x1af0` (Ghidra `0x101af0`): registers 4 two-argument `SQLITE_UTF8` aggregate functions used by Calibre `metadata.db` views:
  1. `sortconcat(id, val)` — step `0x14c0` (`FUN_001014c0`), finalize `0x16b0` (`FUN_001016b0`): accumulates `(id: i32, val: UTF-8)` pairs (initial buffer `100` entries, grows by `+100`), sorts ascending by `id` via `qsort` (`0x1100`), and joins non-empty values with delimiter `0x2c` (`','`).
  2. `sortconcat_bar(id, val)` — step `0x14c0` (`FUN_001014c0`), finalize `0x1770` (`FUN_00101770`): identical ascending sort by `id`, joins with delimiter `0x7c` (`'|'`).
  3. `sortconcat_amper(id, val)` — step `0x14c0` (`FUN_001014c0`), finalize `0x1830` (`FUN_00101830`): identical ascending sort by `id`, joins with delimiter `0x26` (`'&'`).
  4. `identifiers_concat(type, val)` — step `0x18f0` (`FUN_001018f0`), finalize `0x1300` (`FUN_00101300`): formats each pair as `"%s:%s"` (initial buffer `100`, grows by `+100`) and joins all entries with delimiter `0x2c` (`','`).
- Implemented directly in `app/src/db.rs::register_calibre_sqlite_functions`.

### 8.2 `cPalmdoc.so` (`/usr/lib/calibre/calibre/plugins/cPalmdoc.so`)
- SHA-256: `50865dba9aa59eb02ced7e942dbd60fd0cbc27273fe6d012bb73481f3711e63f`
- `decompress` — ELF `0x1150` (Ghidra `0x101150`): exact PalmDOC / MOBI LZ77 decode rules:
  - `b in 0x01..=0x08`: copy next `b` raw bytes verbatim.
  - `b == 0x00 || (0x09..=0x7F)`: emit literal byte `b`.
  - `b in 0x80..=0xBF`: read 2-byte big-endian `pair = (b << 8) + next`; `distance = (pair & 0x3FFF) >> 3` (`1..=2047`), `length = (pair & 0x07) + 3` (`3..=10`), copy `length` bytes from `out.len() - distance`.
  - `b in 0xC0..=0xFF`: emit ASCII space (`0x20`) followed by literal `b - 0x80` (`b ^ 0x80`).
- `compress` — ELF `0x1570` (Ghidra `0x101570`): sliding window max distance `0x7FF` (`2047`), match lengths `3..=10`, space+ASCII pair `0x40..=0x7F` encoded as `c + 0x80`, raw literal run length `1..=8`.
- Implemented in `app/src/viewer_engine.rs::decompress_palmdoc`.

### 8.3 `speedup.so` (`/usr/lib/calibre/calibre/plugins/speedup.so`)
- SHA-256: `76a5f96e8cdce31460aa277b32ea9e97559dfc0c6d43c395407c468b95827bcb`
- `parse_date` — ELF `0x2330` (Ghidra `0x102330`): parses Calibre `metadata.db` ISO timestamps by skipping leading ASCII whitespace (`0x09..=0x0D`, `' '`), requiring `strlen > 18` (`0x12`), reading 4-digit year at `+0`, 2-digit month at `+5`, day at `+8`, hour at `+0x0b`, minute at `+0x0e`, second at `+0x11`, and optional timezone offset at `len - 6` (`'+'` = `+1`, `'-'` = `-1`, offset seconds = `(hh * 60 + mm) * sign * 60`).
