# AGENTS.md — Guía para agentes en FerriShelves

Este documento describe la arquitectura, convenciones, comandos y reglas de compatibilidad de **FerriShelves**, un gestor de bibliotecas de e-books y lector nativo en Rust 100% compatible con Calibre.

## 1. Resumen del proyecto y stack

- **Lenguaje y edición**: Rust (edition `2021`), binario único `ferrishelves` (`Cargo.toml`).
- **Interfaz gráfica**: `eframe` / `egui` `0.38` con renderizado nativo acelerado por GPU, barra de título personalizada (`with_decorations(false)`), temas Solid Dark / Solid Light e iconos vectoriales animados de `animateicons` (`egui` + `lucide`).
- **Base de datos**: `rusqlite` `0.43` con `bundled`, `functions` y `collation` (SQLite embebido, compatibilidad directa con `metadata.db` de Calibre).
- **Red y servidor local**: `tiny_http` `0.12` (servidor HTTP + catálogo OPDS local, detenido por defecto) y `ureq` `3` (`rustls`, descarga de feeds/catálogos).
- **Documentos e imágenes**: `zip` `9`, `quick-xml` `0.42`, `image` `0.25` (`png`, `jpeg`, `webp`, `gif`, `bmp`).
- **Landing page**: HTML, CSS y JavaScript vanilla en `landing/` (multilingüe `es`/`ca`/`en`, sin dependencias ni CDNs externos).
- **Empaquetado y CI/CD**: `.github/workflows/ci.yml`, `.github/workflows/release.yml` y `packaging/` (`.desktop`, `.svg`, Arch `PKGBUILD`).

## 2. Comandos habituales de desarrollo y verificación

```bash
# Comprobación rápida de compilación (todos los targets, respetando Cargo.lock)
cargo check --all-targets --locked

# Ejecutar suite de tests unitarios y de integración
cargo test --locked

# Compilación release optimizada (LTO fat, strip symbols)
cargo build --release --locked
```

### Dependencias de sistema en Linux (CI / desarrollo local)

```bash
sudo apt-get install -y --no-install-recommends \
  pkg-config libxkbcommon-dev libwayland-dev libgtk-3-dev \
  libgl1-mesa-dev libegl1-mesa-dev libasound2-dev poppler-utils
```

> **Nota**: `poppler-utils` (`pdfinfo`, `pdftoppm`, `pdftotext`) es necesario en runtime para el renderizado multipágina de PDF y para el test `pdf_to_epub_conversion_and_native_pdf_viewer_work_without_crashing`.

### Flags de línea de comandos del binario

- `--library <ruta>` / `--library=<ruta>`: abre directamente una biblioteca de Calibre (carpeta o `metadata.db`).
- `--open-reader`: abre directamente el lector nativo para el primer libro.
- `--start-screen`: fuerza el arranque en la pantalla de inicio.
- `--screenshot <archivo.png>` / `--screenshot=<archivo.png>`: captura automática de pantalla sin activar el foco ni modificar librerías recientes.

## 3. Mapa de arquitectura y módulos

### Núcleo (`src/`)

- `src/main.rs`: punto de entrada, parseo de CLI, icono vectorial RGBA (`128x128`), registro del `.desktop`/icono en Linux Wayland y suite de tests (`mod tests`).
- `src/model.rs`: estructuras de dominio (`Book`, `BookFormat`, `Chapter`, `Annotation`, `VirtualLibrary`, `CustomColumn`, `ConversionOptions`, `AppPreferences`, `ViewMode`, `WorkspaceMode`) y las 62 extensiones soportadas (`BOOK_EXTENSIONS`).
- `src/db.rs`: lectura/escritura compatible con `metadata.db` de Calibre, funciones y agregados SQLite personalizados (`title_sort`, `author_to_author_sort`, `sortconcat`, `sortconcat_bar`, `sortconcat_amper`, `identifiers_concat`), detección de carpetas huérfanas (`scan_library_directory_for_orphans`), integridad y reparación/reconstrucción desde `metadata.opf` (`repair_calibre_library`).
- `src/ebook.rs`: importación de libros, escritura/lectura EPUB, conversión de formatos (`convert_book`), evaluación de plantillas (`eval_template`), exportación de catálogos, generación de portadas y utilidades de edición/pulido.
- `src/viewer_engine.rs`: motor de extracción y renderizado para EPUB, PDF (vía Poppler), CBZ, MOBI/AZW3 (descompresión PalmDOC LZ77), DOCX, DOC (OLE2 + `antiword`/`catdoc` opcional), ODT, FB2 y RTF.
- `src/search.rs`: motor de búsqueda booleana compatible con Calibre (`AND`, `OR`, `NOT`, `-`, prefijos `author:`, `tag:`, `rating:>=4`, `format:`, `vl:`, `#custom:`) y búsqueda a texto completo (`run_full_text_search`).
- `src/server.rs`: servidor HTTP y catálogo OPDS local (`ContentServer`).
- `src/recent.rs`: persistencia de librerías recientes (`recent_libraries.json`).
- `src/theme.rs`: paleta `ArtCraftPalette` (Dark/Light), radio de esquina `RADIUS = 5px`, carga de fuentes del sistema con fallback a fuentes embebidas de `egui`.
- `src/icons.rs`: iconos vectoriales animados de `animateicons::egui` (`lucide`), con reproducción activada al pasar el cursor (`0%` CPU en reposo) y relleno exacto para estrellas de valoración.

### Interfaz (`src/ui/`)

- `src/ui/mod.rs`: estado global `FerriShelvesApp`, bucle de eventos, atajos de teclado, coordinación de tareas asíncronas y barra de progreso unificada.
- `src/ui/start_screen.rs`: pantalla de inicio con barra lateral azul, acciones rápidas y lista de librerías recientes.
- `src/ui/library_views.rs`: 4 vistas de estudio (Lista/Tabla, Cuadrícula de portadas, Estantería logarítmica con ancho de lomo estilo Calibre, Navegador dividido).
- `src/ui/tag_browser.rs`: navegador lateral de categorías y bibliotecas virtuales con caché `TagBrowserCache`.
- `src/ui/book_details.rs`: panel inspector derecho de metadatos, portada, valoración y formatos.
- `src/ui/covers.rs`: `CoverTextureCache` asíncrono con pool de 4 hilos y caché de miniaturas en disco.
- `src/ui/reader.rs`: lector nativo multicapítulo (texto reflujo, PDF multipágina virtualizado y cómics CBZ) con temas tipográficos, índice y anotaciones.
- `src/ui/editor.rs`: editor de código XHTML/CSS e índice (ToC) de EPUB.
- `src/ui/dialogs.rs`: diálogos modales (edición de metadatos, conversión, mantenimiento/reparación SQLite, reescaneo de huérfanos, servidor de contenido, preferencias, etc.).

## 4. Invariantes críticos y reglas de diseño

1. **Compatibilidad estricta con Calibre**:
   - Antes de modificar reglas de ordenación, esquema SQLite, fórmulas de estantería, conversión o decodificación PalmDOC, consulta `MECHANICS.md` y `mechanics.json`.
   - Mantén registradas todas las funciones SQLite personalizadas (`register_calibre_sqlite_functions`) en cualquier conexión que abra o escriba un `metadata.db` de Calibre.
   - Las valoraciones (`ratings.rating`) siguen la escala entera `0..=10` de Calibre (`2` unidades = `1` estrella).
2. **Cero bloqueos en el hilo de UI (compatibilidad con OneDrive / NAS)**:
   - Nunca hagas I/O de red/disco pesado ni escaneos de carpetas dentro del bucle de renderizado de `egui`.
   - Toda operación costosa (abrir biblioteca, abrir libro en el lector, convertir formatos, reescanear huérfanos, reparar SQLite, persistir lotes en BD, decodificar portadas) debe ejecutarse en hilos en segundo plano comunicados por `std::sync::mpsc` y despertar la UI con `ctx.request_repaint()`.
3. **Consistencia de caché y estado**:
   - Cada vez que se modifique `self.books` (importar, borrar, editar metadatos, reescanear, crear/abrir biblioteca), llama a `self.bump_library_revision()` para invalidar `TagBrowserCache` y a `self.server.update_snapshot(&self.books)` para sincronizar el servidor OPDS.
4. **Privacidad y servidor local**:
   - `ContentServer` debe permanecer **detenido por defecto** y solo iniciarse por acción explícita del usuario. No añadas telemetría ni llamadas de red automáticas al iniciar la app.
5. **Lenguaje visual**:
   - Respeta la paleta `ArtCraftPalette` (`src/theme.rs`), bordes hairline de `1px`, radio `RADIUS` (`5px`) y soporte tanto en modo oscuro como en modo claro.
   - Reutiliza o añade iconos vectoriales animados en `src/icons.rs` usando `animateicons` (`lucide`) en lugar de añadir assets rasterizados innecesarios o trazos manuales estáticos.
6. **Herramientas externas opcionales**:
   - Herramientas como `pdfinfo`, `pdftoppm`, `pdftotext`, `antiword`, `catdoc` o `/usr/bin/ebook-convert` son opcionales en runtime; su ausencia nunca debe provocar `panic!`, sino degradar con elegancia a los extractores puros en Rust o a un mensaje claro al usuario.

## 5. Convenciones de testing y calidad

- Ejecuta siempre `cargo check --all-targets --locked` y `cargo test --locked` tras realizar cambios en Rust.
- Los tests deben ser 100% autocontenidos, crear directorios temporales únicos en `std::env::temp_dir()` (con `uuid::Uuid::new_v4()`) y limpiarlos al finalizar.
- No dejes archivos generados de pruebas, capturas o binarios dentro de `dist/` o `shots/` en el control de versiones (están en `.gitignore`).
- Si añades, actualizas o eliminas crates en `Cargo.toml` / `Cargo.lock`, regenera o actualiza `THIRD_PARTY_LICENSES.md` para reflejar el árbol de dependencias vigente.
- Si modificas `landing/`, mantén sincronizadas las traducciones (`es`, `ca`, `en`) en `landing/app.js` y evita introducir dependencias externas o frameworks pesados.
