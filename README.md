# FerriShelves

**FerriShelves** es un gestor de bibliotecas de libros electrónicos y lector nativo escrito en **Rust**, 100% compatible con las bases de datos `metadata.db` de Calibre.

## Características principales

- **100% Rust nativo + GPU (`eframe`/`egui`)**: arranque instantáneo, sin Electron y ejecutable optimizado de ~18 MB.
- **Compatible con Calibre**: lee y escribe `metadata.db` directamente, incluyendo funciones y agregados SQLite nativos (`title_sort`, `author_to_author_sort`, `sortconcat`, `identifiers_concat`).
- **Sin bloqueos en la nube**: carga asíncrona en segundo plano y caché SSD de miniaturas para bibliotecas alojadas en OneDrive, Google Drive o NAS.
- **Lector nativo integrado**: EPUB multicapítulo, PDF multipágina virtualizado, cómics CBZ y documentos MOBI, AZW3, DOC, DOCX, ODT, FB2 y RTF.
- **4 vistas de estudio + Pantalla de inicio**: Lista, Cuadrícula de portadas, Estantería logarítmica, Navegador dividido y lista persistente de librerías recientes.
- **Reparación y mantenimiento SQLite**: copia de seguridad automática con fecha y reconstrucción completa desde `metadata.opf` si `metadata.db` está dañado.
- **Servidor HTTP y catálogo OPDS local**, conversor de formatos y editor de ePub/ToC.

## Compilar desde el código fuente

```bash
cargo build --release
cargo test
```

## Landing page

La página web de presentación (HTML, CSS y JavaScript) se encuentra en `landing/index.html`.

## Releases automáticos

Al etiquetar una versión (`git tag v1.0.0 && git push origin v1.0.0`), GitHub Actions genera automáticamente los paquetes para:

- **Linux**: binario `.tar.gz`, `AppImage`, paquete Debian/Ubuntu (`.deb`), paquete RPM (`.rpm`) y paquete Arch Linux (`.pkg.tar.zst`).
- **Windows**: binario `.exe` empaquetado en `.zip`.
- **macOS**: bundle `.app` y `.dmg` / `.tar.gz` para Apple Silicon (`arm64`) e Intel (`x86_64`).
