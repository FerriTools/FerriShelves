use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

/// All 62 e-book extensions supported by Calibre (from calibre/ebooks/__init__.py BOOK_EXTENSIONS).
pub const BOOK_EXTENSIONS: &[&str] = &[
    "epub", "pdf", "mobi", "azw3", "azw", "kepub", "kfx", "cbz", "cbr", "cb7", "cbc", "fb2",
    "fbz", "docx", "docm", "doc", "odt", "rtf", "txt", "txtz", "text", "md", "markdown",
    "html", "htm", "xhtml", "xhtm", "htmlz", "djvu", "djv", "lrf", "lrx", "lit", "pdb", "updb",
    "prc", "chm", "tpz", "azw1", "azw4", "pml", "pmlz", "snb", "xps", "oxps", "rb", "imp",
    "oebzip", "rar", "zip", "pdr", "mbp", "tan", "book", "zbf", "pobi", "textile", "ibook",
    "ibooks", "iba", "ps", "kpf",
];

pub const CONVERT_OUTPUT_FORMATS: &[&str] = &[
    "EPUB", "PDF", "HTML", "MD", "TXT", "AZW3", "MOBI", "DOCX", "FB2", "RTF", "KEPUB",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookFormat {
    pub format: String, // Uppercase e.g. "EPUB", "PDF", "AZW3"
    pub size_bytes: u64,
    pub filename: String,
    pub path: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chapter {
    pub title: String,
    pub href: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Annotation {
    pub id: String,
    pub book_id: i64,
    pub format: String,
    pub annot_type: AnnotationType,
    pub chapter: String,
    pub highlighted_text: String,
    pub notes: String,
    pub color: String, // "amber", "cobalt", "emerald", "coral"
    pub timestamp: String,
    pub pos_frac: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnnotationType {
    Highlight,
    Bookmark,
    Note,
}

impl AnnotationType {
    pub fn label(self) -> &'static str {
        match self {
            Self::Highlight => "Highlight",
            Self::Bookmark => "Bookmark",
            Self::Note => "Note",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoverTemplate {
    SwissGrid,
    ArchitecturalBand,
    ClassicFrame,
    BrutalistMono,
    DiagonalSplit,
}

impl CoverTemplate {
    pub const ALL: &'static [CoverTemplate] = &[
        CoverTemplate::SwissGrid,
        CoverTemplate::ArchitecturalBand,
        CoverTemplate::ClassicFrame,
        CoverTemplate::BrutalistMono,
        CoverTemplate::DiagonalSplit,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::SwissGrid => "Swiss Grid",
            Self::ArchitecturalBand => "Architectural Band",
            Self::ClassicFrame => "Editorial Frame",
            Self::BrutalistMono => "Brutalist Mono",
            Self::DiagonalSplit => "Diagonal Split",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Book {
    pub id: i64,
    pub title: String,
    pub title_sort: String,
    pub authors: Vec<String>,
    pub author_sort: String,
    pub series: Option<String>,
    pub series_index: f64,
    /// Calibre scale: 0..=10 (2 units = 1 star; 10 = 5 stars)
    pub rating: u8,
    pub tags: Vec<String>,
    pub publisher: String,
    pub pubdate: String,       // YYYY-MM-DD
    pub timestamp: String,     // Date added YYYY-MM-DD
    pub last_modified: String, // YYYY-MM-DD
    pub languages: Vec<String>,
    pub comments: String,
    pub identifiers: BTreeMap<String, String>,
    pub formats: Vec<BookFormat>,
    pub custom_values: BTreeMap<String, String>,
    pub has_cover: bool,
    pub cover_path: Option<PathBuf>,
    pub cover_hue: u16,
    pub cover_template: CoverTemplate,
    pub marked: bool,
    pub on_device: bool,
    pub pages: u32,
    pub uuid: String,
    pub rel_path: String,
    pub read_progress: f32,
    pub chapters: Vec<Chapter>,
}

impl Book {
    pub fn authors_display(&self) -> String {
        if self.authors.is_empty() {
            "Unknown".to_owned()
        } else {
            self.authors.join(" & ")
        }
    }

    pub fn series_display(&self) -> String {
        match &self.series {
            Some(s) if !s.is_empty() => {
                if (self.series_index.fract()).abs() < 1e-6 {
                    format!("{s} [{}]", self.series_index as i64)
                } else {
                    format!("{s} [{:.1}]", self.series_index)
                }
            }
            _ => String::new(),
        }
    }

    pub fn primary_size_bytes(&self) -> u64 {
        self.formats
            .iter()
            .map(|f| f.size_bytes)
            .max()
            .unwrap_or(0)
    }

    pub fn format_size_human(bytes: u64) -> String {
        if bytes == 0 {
            return "—".to_owned();
        }
        const KB: f64 = 1024.0;
        const MB: f64 = 1024.0 * 1024.0;
        let b = bytes as f64;
        if b >= MB {
            format!("{:.2} MB", b / MB)
        } else if b >= KB {
            format!("{:.0} KB", b / KB)
        } else {
            format!("{bytes} B")
        }
    }

    pub fn stars(&self) -> u8 {
        (self.rating.min(10) + 1) / 2
    }

    pub fn set_stars(&mut self, stars: u8) {
        self.rating = stars.min(5) * 2;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomColumn {
    pub id: i64,
    pub label: String, // lookup key without '#'
    pub name: String,  // display heading
    pub datatype: String, // text, int, float, bool, rating, datetime, comments, series
    pub is_multiple: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VirtualLibrary {
    pub name: String,
    pub query: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedSearch {
    pub name: String,
    pub query: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryNote {
    pub category: String, // "authors", "tags", "series", "publishers"
    pub item: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewsFeed {
    pub id: String,
    pub title: String,
    pub url: String,
    pub category: String,
    pub schedule: String,
    pub last_fetched: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapperRule {
    pub field: String,      // "tags" or "authors"
    pub pattern: String,    // match string
    pub action: String,     // "replace", "remove", "lowercase", "uppercase", "split"
    pub replacement: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversionOptions {
    pub input_format: String,
    pub output_format: String,
    pub base_font_size: f32,
    pub line_height: f32,
    pub margin_top: f32,
    pub margin_bottom: f32,
    pub margin_left: f32,
    pub margin_right: f32,
    pub remove_paragraph_spacing: bool,
    pub indent_size: f32,
    pub smart_punctuation: bool,
    pub heuristic_processing: bool,
    pub insert_metadata_jacket: bool,
    pub generate_toc: bool,
    pub toc_max_links: u32,
    pub chapter_xpath: String,
    pub page_breaks_before: String,
    pub output_profile: String,
    pub preserve_cover_aspect: bool,
    pub embed_all_fonts: bool,
}

impl Default for ConversionOptions {
    fn default() -> Self {
        Self {
            input_format: "EPUB".to_owned(),
            output_format: "PDF".to_owned(),
            base_font_size: 11.5,
            line_height: 1.20,
            margin_top: 5.0,
            margin_bottom: 5.0,
            margin_left: 5.0,
            margin_right: 5.0,
            remove_paragraph_spacing: false,
            indent_size: 1.5,
            smart_punctuation: true,
            heuristic_processing: false,
            insert_metadata_jacket: true,
            generate_toc: true,
            toc_max_links: 50,
            chapter_xpath: "//*[name()='h1' or name()='h2']".to_owned(),
            page_breaks_before: "//*[name()='h1' or name()='h2']".to_owned(),
            output_profile: "Generic e-ink HD".to_owned(),
            preserve_cover_aspect: true,
            embed_all_fonts: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewMode {
    Table,
    CoverGrid,
    Bookshelf,
    SplitBrowser,
}

impl ViewMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Table => "List",
            Self::CoverGrid => "Cover Grid",
            Self::Bookshelf => "Bookshelf",
            Self::SplitBrowser => "Cover Browser",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceMode {
    Start,
    Library,
    Reader,
    Editor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortColumn {
    Id,
    Title,
    Authors,
    Rating,
    Series,
    Publisher,
    Published,
    Added,
    Size,
    Pages,
    Languages,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriFilter {
    Include,
    Exclude,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReaderTheme {
    Obsidian,
    WarmSepia,
    CrispPaper,
    MidnightSlate,
}

impl ReaderTheme {
    pub fn label(self) -> &'static str {
        match self {
            Self::Obsidian => "Obsidian",
            Self::WarmSepia => "Warm Sepia",
            Self::CrispPaper => "Crisp Paper",
            Self::MidnightSlate => "Midnight",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppPreferences {
    pub dark_mode: bool,
    pub show_tag_browser: bool,
    pub show_book_details: bool,
    pub show_quickview: bool,
    pub show_row_numbers: bool,
    pub cover_grid_show_title: bool,
    pub cover_grid_card_width: f32,
    pub bookshelf_font_scale: f32,
    pub tag_browser_show_counts: bool,
    pub tag_browser_match_all: bool,
    pub highlight_search_mode: bool,
    pub default_output_format: String,
    pub save_template: String,
    pub device_folder: String,
    pub server_port: u16,
    pub reader_font_size: f32,
    pub reader_line_height: f32,
    pub reader_margin_px: f32,
    pub reader_theme: ReaderTheme,
    pub reader_serif: bool,
    pub visible_columns: HashMap<String, bool>,
}

impl Default for AppPreferences {
    fn default() -> Self {
        let mut cols = HashMap::new();
        for c in [
            "title", "authors", "rating", "series", "tags", "formats", "publisher", "pubdate",
            "size", "pages", "languages", "added",
        ] {
            cols.insert(c.to_owned(), true);
        }
        Self {
            dark_mode: true,
            show_tag_browser: true,
            show_book_details: true,
            show_quickview: false,
            show_row_numbers: true,
            cover_grid_show_title: true,
            cover_grid_card_width: 148.0,
            bookshelf_font_scale: 1.0,
            tag_browser_show_counts: true,
            tag_browser_match_all: true,
            highlight_search_mode: false,
            default_output_format: "EPUB".to_owned(),
            save_template: "{author_sort}/{title}/{title} - {authors}".to_owned(),
            device_folder: String::new(),
            server_port: 8080,
            reader_font_size: 16.0,
            reader_line_height: 1.62,
            reader_margin_px: 72.0,
            reader_theme: ReaderTheme::Obsidian,
            reader_serif: false,
            visible_columns: cols,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BackgroundJob {
    pub id: usize,
    pub title: String,
    pub status: String,
    #[allow(dead_code)]
    pub progress: f32,
    pub log: String,
    pub completed: bool,
}

#[derive(Debug, Clone)]
pub struct TrashEntry {
    pub book: Book,
    pub deleted_at: String,
}

#[derive(Debug, Clone)]
pub struct FtsHit {
    pub book_id: i64,
    pub book_title: String,
    pub authors: String,
    pub chapter_idx: usize,
    pub chapter_title: String,
    pub snippet: String,
}

#[derive(Debug, Clone)]
pub struct CatalogItemResult {
    pub title: String,
    pub author: String,
    pub year: String,
    pub isbn: String,
    pub source: String,
    pub format: String,
    pub description: String,
}
