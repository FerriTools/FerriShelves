(() => {
  const TRANSLATIONS = {
    es: {
      page_title: 'FerriShelves — Gestor y lector nativo de bibliotecas de e-books en Rust',
      page_desc:
        'FerriShelves es un gestor de bibliotecas de libros electrónicos y lector nativo escrito en Rust, 100% compatible con Calibre, ultrarrápido y sin bloqueos incluso en carpetas en la nube.',
      skip_link: 'Saltar al contenido principal',
      nav_label: 'Navegación principal',
      lang_label: 'Idioma',
      nav_features: 'Características',
      nav_screenshots: 'Pantallazos',
      nav_formats: 'Formatos',
      nav_performance: 'Rendimiento',
      nav_download: 'Descargar',
      theme_toggle_title: 'Cambiar entre modo oscuro y claro',
      theme_to_light_sr: 'Cambiar a tema claro',
      theme_to_dark_sr: 'Cambiar a tema oscuro',
      theme_light: 'Claro',
      theme_dark: 'Oscuro',
      hero_eyebrow: '100% Rust nativo · Compatible con Calibre',
      hero_title_before: 'Tu biblioteca de e-books, ',
      hero_title_accent: 'a velocidad nativa',
      hero_title_after: '.',
      hero_lead:
        'FerriShelves organiza, convierte y lee toda tu colección de libros electrónicos en una aplicación de escritorio ultraligera con interfaz acelerada por GPU. Abre bibliotecas de Calibre con miles de libros al instante —incluso alojadas en OneDrive o NAS— sin congelaciones ni dependencias pesadas.',
      hero_cta_primary: 'Descargar versión v1.0',
      hero_cta_secondary: 'Ver pantallazos',
      hl_1: 'Binario único de ~18 MB',
      hl_2: 'Lectura directa de metadata.db',
      hl_3: 'Lector EPUB, PDF y CBZ integrado',
      hl_4: 'Servidor local HTTP y OPDS',
      tab_library: 'Biblioteca',
      tab_start: 'Pantalla de inicio',
      tab_reader: 'Lector nativo',
      stage_zoom: 'Ampliar ↗',
      metric_1: 'Ejecutable nativo sin runtime pesado ni Electron',
      metric_2: 'Extensiones reconocidas entre libros, cómics y documentos',
      metric_3: 'Compatible con bibliotecas y metadata.db de Calibre',
      metric_4_val: '4 vistas',
      metric_4: 'Lista, Cuadrícula de portadas, Estantería y Navegador',
      feat_kicker: 'Diseñada para coleccionistas y lectores exigentes',
      feat_title: 'Todo el poder de un estudio editorial, sin la lentitud de siempre',
      feat_lead:
        'Construida desde cero en Rust con SQLite embebido y renderizado nativo para que gestionar miles de libros se sienta tan inmediato como abrir una nota.',
      f1_title: 'Cero bloqueos en OneDrive y NAS',
      f1_desc:
        'Al abrir una biblioteca solo lee metadata.db en segundo plano, sin recorrer miles de carpetas por red. Las portadas se cargan de forma asíncrona con caché local en SSD.',
      f2_title: 'Pantalla de inicio y librerías recientes',
      f2_desc:
        'Guarda automáticamente la ubicación, fecha y total de libros de cada biblioteca que abras. Cambia entre colecciones con un clic o crea una nueva base de datos SQLite en segundos.',
      f3_title: 'Lector nativo multicapítulo',
      f3_desc:
        'Lee EPUB completos con tabla de contenidos, PDF multipágina con renderizado virtualizado, cómics CBZ y documentos MOBI, AZW3, DOC, DOCX, ODT, FB2 y RTF sin salir de la app.',
      f4_title: 'Búsqueda avanzada y texto completo',
      f4_desc:
        'Filtra al instante con expresiones booleanas tipo Calibre (author:, tag:, rating:>=4, format:epub), bibliotecas virtuales y búsqueda de pasajes dentro del texto.',
      f5_title: 'Conversor, editor ePub y reparación SQLite',
      f5_desc:
        'Convierte entre EPUB, PDF, HTML, Markdown y TXT, edita XHTML/CSS y el índice, reescanea carpetas huérfanas y repara bases de datos dañadas reconstruyéndolas desde metadata.opf.',
      f6_title: 'Servidor HTTP y catálogo OPDS',
      f6_desc:
        'Comparte tu biblioteca en tu red local con un clic para descargar y leer libros directamente desde tu Kobo, Kindle, tablet o teléfono móvil.',
      gal_kicker: 'Capturas reales de FerriShelves v1.0',
      gal_title: 'Una interfaz moderna, limpia y coherente de principio a fin',
      gal_lead: 'Haz clic en cualquiera de las pantallas para inspeccionar los detalles a tamaño completo.',
      shot_badge: 'Ver en grande',
      s1_title: 'Biblioteca principal e Inspector',
      s1_desc:
        'Navegador de etiquetas y bibliotecas virtuales a la izquierda, catálogo instantáneo en el centro e inspector con portada, estrellas editables y apertura directa por formato.',
      s2_title: 'Pantalla de inicio con librerías recientes',
      s2_desc:
        'Accede a tus ubicaciones recientes con ruta, fecha y número de libros, abre carpetas de Calibre con Ctrl+O o explora cualquiera de las cuatro vistas de estudio.',
      s3_title: 'Lector nativo sin distracciones',
      s3_desc:
        'Lectura continua multicapítulo con barra lateral de índice, marcadores, búsqueda interna y 4 temas tipográficos (Obsidian, Warm Sepia, Crisp Paper y Midnight).',
      fmt_kicker: 'Compatibilidad real',
      fmt_title: 'Tus libros, cómics y documentos en un solo lugar',
      fmt_lead: 'Filtra por categoría para ver los formatos soportados de forma nativa.',
      flt_all: 'Todos',
      flt_ebook: 'E-Books',
      flt_doc: 'Documentos',
      flt_comic: 'Cómics',
      flt_convert: 'Conversión',
      perf_kicker: 'Ingeniería nativa',
      perf_title: 'Por qué elegir una aplicación en Rust puro',
      th_aspect: 'Aspecto',
      th_fs: 'FerriShelves (Rust nativo)',
      th_other: 'Gestores clásicos / Electron',
      r1_k: 'Tamaño de distribución',
      r1_fs: '~18 MB (8 MB comprimido)',
      r1_o: '150 – 450 MB',
      r2_k: 'Carga en carpetas OneDrive / red',
      r2_fs: 'Lectura exclusiva de SQLite en segundo plano',
      r2_o: 'Bloqueos al consultar archivos uno a uno',
      r3_k: 'Interfaz gráfica',
      r3_fs: 'Renderizado directo en GPU (60+ FPS)',
      r3_o: 'DOM pesado o widgets heredados',
      r4_k: 'Compatibilidad de datos',
      r4_fs: 'Lee y escribe metadata.db de Calibre',
      r4_o: 'Base de datos propia o acoplada',
      r5_k: 'Privacidad',
      r5_fs: '100% local, sin telemetría ni cuentas',
      r5_o: 'Variable',
      cta_kicker: 'Lista para usar hoy mismo',
      cta_title: 'Lleva tu biblioteca al siguiente nivel con FerriShelves',
      cta_desc:
        'Compilada sin símbolos de depuración y con optimizaciones LTO completas. Abre tu carpeta actual de Calibre sin migrar ni duplicar ni un solo libro.',
      cta_btn: 'Descargar para Linux x86_64 (.tar.gz)',
      cta_meta: 'v1.0.0 · Linux, Windows y macOS · 100% local',
      footer_tagline: '· Estudio nativo de bibliotecas de e-books en Rust',
      footer_home: 'Inicio',
      lb_prev: '← Anterior',
      lb_next: 'Siguiente →',
      lb_close: 'Cerrar',
      shots: [
        {
          id: 'library',
          title: 'Biblioteca principal e Inspector',
          src: 'assets/library.png',
          alt: 'Vista principal de la biblioteca en FerriShelves con navegador de etiquetas, tabla de libros e inspector lateral',
          caption:
            'Espacio de trabajo principal con bibliotecas virtuales, filtros instantáneos, tabla ordenable e inspector de metadatos y formatos.',
        },
        {
          id: 'start',
          title: 'Pantalla de inicio y librerías recientes',
          src: 'assets/start.png',
          alt: 'Pantalla de inicio de FerriShelves con barra lateral azul, accesos rápidos y lista de librerías recientes',
          caption:
            'Acceso instantáneo a tus librerías recientes con ruta, fecha y número de libros, además de vistas previas de espacio de trabajo.',
        },
        {
          id: 'reader',
          title: 'Lector nativo multicapítulo',
          src: 'assets/reader.png',
          alt: 'Lector nativo integrado de FerriShelves leyendo un EPUB con índice de capítulos y notas',
          caption:
            'Lectura fluida de EPUB, PDF y cómics CBZ con tabla de contenidos lateral, marcadores, búsqueda interna y 4 temas tipográficos.',
        },
      ],
    },
    ca: {
      page_title: 'FerriShelves — Gestor i lector natiu de biblioteques d’e-books en Rust',
      page_desc:
        'FerriShelves és un gestor de biblioteques de llibres electrònics i lector natiu escrit en Rust, 100% compatible amb Calibre, ultraràpid i sense bloquejos fins i tot en carpetes al núvol.',
      skip_link: 'Saltar al contingut principal',
      nav_label: 'Navegació principal',
      lang_label: 'Idioma',
      nav_features: 'Característiques',
      nav_screenshots: 'Captures',
      nav_formats: 'Formats',
      nav_performance: 'Rendiment',
      nav_download: 'Descarregar',
      theme_toggle_title: 'Canviar entre mode fosc i clar',
      theme_to_light_sr: 'Canviar al tema clar',
      theme_to_dark_sr: 'Canviar al tema fosc',
      theme_light: 'Clar',
      theme_dark: 'Fosc',
      hero_eyebrow: '100% Rust natiu · Compatible amb Calibre',
      hero_title_before: 'La teva biblioteca d’e-books, ',
      hero_title_accent: 'a velocitat nativa',
      hero_title_after: '.',
      hero_lead:
        'FerriShelves organitza, converteix i llegeix tota la teva col·lecció de llibres electrònics en una aplicació d’escriptori ultralleugera accelerada per GPU. Obre biblioteques de Calibre amb milers de llibres a l’instant —fins i tot a OneDrive o NAS— sense bloquejos ni dependències pesades.',
      hero_cta_primary: 'Descarregar versió v1.0',
      hero_cta_secondary: 'Veure captures',
      hl_1: 'Binari únic de ~18 MB',
      hl_2: 'Lectura directa de metadata.db',
      hl_3: 'Lector EPUB, PDF i CBZ integrat',
      hl_4: 'Servidor local HTTP i OPDS',
      tab_library: 'Biblioteca',
      tab_start: 'Pantalla d’inici',
      tab_reader: 'Lector natiu',
      stage_zoom: 'Ampliar ↗',
      metric_1: 'Executable natiu sense runtime pesat ni Electron',
      metric_2: 'Extensions reconegudes entre llibres, còmics i documents',
      metric_3: 'Compatible amb biblioteques i metadata.db de Calibre',
      metric_4_val: '4 vistes',
      metric_4: 'Llista, Graella de portades, Prestatgeria i Navegador',
      feat_kicker: 'Dissenyada per a col·leccionistes i lectors exigents',
      feat_title: 'Tot el poder d’un estudi editorial, sense la lentitud habitual',
      feat_lead:
        'Construïda des de zero en Rust amb SQLite integrat i renderitzat natiu perquè gestionar milers de llibres se senti tan immediat com obrir una nota.',
      f1_title: 'Zero bloquejos a OneDrive i NAS',
      f1_desc:
        'En obrir una biblioteca només llegeix metadata.db en segon pla, sense recórrer milers de carpetes per xarxa. Les portades es carreguen de forma asíncrona amb memòria cau local en SSD.',
      f2_title: 'Pantalla d’inici i biblioteques recents',
      f2_desc:
        'Desa automàticament la ubicació, la data i el nombre de llibres de cada biblioteca que obris. Canvia entre col·leccions amb un clic o crea una nova base de dades SQLite en segons.',
      f3_title: 'Lector natiu multicapítol',
      f3_desc:
        'Llegeix EPUB complets amb índex de continguts, PDF multipàgina amb renderitzat virtualitzat, còmics CBZ i documents MOBI, AZW3, DOC, DOCX, ODT, FB2 i RTF sense sortir de l’app.',
      f4_title: 'Cerca avançada i text complet',
      f4_desc:
        'Filtra a l’instant amb expressions booleanes tipus Calibre (author:, tag:, rating:>=4, format:epub), biblioteques virtuals i cerca de passatges dins del text.',
      f5_title: 'Conversor, editor ePub i reparació SQLite',
      f5_desc:
        'Converteix entre EPUB, PDF, HTML, Markdown i TXT, edita XHTML/CSS i l’índex, reescaneja carpetes òrfenes i repara bases de dades malmeses reconstruint-les des de metadata.opf.',
      f6_title: 'Servidor HTTP i catàleg OPDS',
      f6_desc:
        'Comparteix la teva biblioteca a la xarxa local amb un clic per descarregar i llegir llibres directament des del teu Kobo, Kindle, tauleta o telèfon mòbil.',
      gal_kicker: 'Captures reals de FerriShelves v1.0',
      gal_title: 'Una interfície moderna, neta i coherent de principi a fi',
      gal_lead: 'Fes clic a qualsevol pantalla per inspeccionar els detalls a mida completa.',
      shot_badge: 'Veure en gran',
      s1_title: 'Biblioteca principal i Inspector',
      s1_desc:
        'Navegador d’etiquetes i biblioteques virtuals a l’esquerra, catàleg instantani al centre i inspector amb portada, estrelles editables i obertura directa per format.',
      s2_title: 'Pantalla d’inici amb biblioteques recents',
      s2_desc:
        'Accedeix a les ubicacions recents amb ruta, data i nombre de llibres, obre carpetes de Calibre amb Ctrl+O o explora qualsevol de les quatre vistes d’estudi.',
      s3_title: 'Lector natiu sense distraccions',
      s3_desc:
        'Lectura contínua multicapítol amb barra lateral d’índex, marcadors, cerca interna i 4 temes tipogràfics (Obsidian, Warm Sepia, Crisp Paper i Midnight).',
      fmt_kicker: 'Compatibilitat real',
      fmt_title: 'Els teus llibres, còmics i documents en un sol lloc',
      fmt_lead: 'Filtra per categoria per veure els formats compatibles de forma nativa.',
      flt_all: 'Tots',
      flt_ebook: 'E-Books',
      flt_doc: 'Documents',
      flt_comic: 'Còmics',
      flt_convert: 'Conversió',
      perf_kicker: 'Enginyeria nativa',
      perf_title: 'Per què triar una aplicació en Rust pur',
      th_aspect: 'Aspecte',
      th_fs: 'FerriShelves (Rust natiu)',
      th_other: 'Gestors clàssics / Electron',
      r1_k: 'Mida de distribució',
      r1_fs: '~18 MB (8 MB comprimit)',
      r1_o: '150 – 450 MB',
      r2_k: 'Càrrega en carpetes OneDrive / xarxa',
      r2_fs: 'Lectura exclusiva de SQLite en segon pla',
      r2_o: 'Bloquejos en consultar fitxers un a un',
      r3_k: 'Interfície gràfica',
      r3_fs: 'Renderitzat directe en GPU (60+ FPS)',
      r3_o: 'DOM pesat o ginys heretats',
      r4_k: 'Compatibilitat de dades',
      r4_fs: 'Llegeix i escriu metadata.db de Calibre',
      r4_o: 'Base de dades pròpia o acoblada',
      r5_k: 'Privadesa',
      r5_fs: '100% local, sense telemetria ni comptes',
      r5_o: 'Variable',
      cta_kicker: 'Llista per fer servir avui mateix',
      cta_title: 'Porta la teva biblioteca al següent nivell amb FerriShelves',
      cta_desc:
        'Compilada sense símbols de depuració i amb optimitzacions LTO completes. Obre la teva carpeta actual de Calibre sense migrar ni duplicar cap llibre.',
      cta_btn: 'Descarregar per a Linux x86_64 (.tar.gz)',
      cta_meta: 'v1.0.0 · Linux, Windows i macOS · 100% local',
      footer_tagline: '· Estudi natiu de biblioteques d’e-books en Rust',
      footer_home: 'Inici',
      lb_prev: '← Anterior',
      lb_next: 'Següent →',
      lb_close: 'Tancar',
      shots: [
        {
          id: 'library',
          title: 'Biblioteca principal i Inspector',
          src: 'assets/library.png',
          alt: 'Vista principal de la biblioteca a FerriShelves amb navegador d’etiquetes, taula de llibres i inspector lateral',
          caption:
            'Espai de treball principal amb biblioteques virtuals, filtres instantanis, taula ordenable i inspector de metadades i formats.',
        },
        {
          id: 'start',
          title: 'Pantalla d’inici i biblioteques recents',
          src: 'assets/start.png',
          alt: 'Pantalla d’inici de FerriShelves amb barra lateral blava, accessos ràpids i llista de biblioteques recents',
          caption:
            'Accés instantani a les teves biblioteques recents amb ruta, data i nombre de llibres, a més de vistes prèvies d’espai de treball.',
        },
        {
          id: 'reader',
          title: 'Lector natiu multicapítol',
          src: 'assets/reader.png',
          alt: 'Lector natiu integrat de FerriShelves llegint un EPUB amb índex de capítols i notes',
          caption:
            'Lectura fluida d’EPUB, PDF i còmics CBZ amb índex lateral, marcadors, cerca interna i 4 temes tipogràfics.',
        },
      ],
    },
    en: {
      page_title: 'FerriShelves — Native Rust E-Book Library Manager & Reader',
      page_desc:
        'FerriShelves is a fast, GPU-accelerated native Rust e-book library studio and multi-format reader, 100% compatible with Calibre metadata.db — even on cloud drives.',
      skip_link: 'Skip to main content',
      nav_label: 'Main navigation',
      lang_label: 'Language',
      nav_features: 'Features',
      nav_screenshots: 'Screenshots',
      nav_formats: 'Formats',
      nav_performance: 'Performance',
      nav_download: 'Download',
      theme_toggle_title: 'Switch between dark and light theme',
      theme_to_light_sr: 'Switch to light theme',
      theme_to_dark_sr: 'Switch to dark theme',
      theme_light: 'Light',
      theme_dark: 'Dark',
      hero_eyebrow: '100% Native Rust · Calibre Compatible',
      hero_title_before: 'Your e-book library, ',
      hero_title_accent: 'at native speed',
      hero_title_after: '.',
      hero_lead:
        'FerriShelves organizes, converts, and reads your entire e-book collection in an ultra-lightweight GPU-accelerated desktop app. Open multi-thousand-book Calibre libraries instantly — even on OneDrive or NAS — with zero freezes and zero heavy runtimes.',
      hero_cta_primary: 'Download v1.0',
      hero_cta_secondary: 'View screenshots',
      hl_1: 'Single ~18 MB native binary',
      hl_2: 'Direct Calibre metadata.db support',
      hl_3: 'Built-in EPUB, PDF & CBZ reader',
      hl_4: 'Local HTTP & OPDS content server',
      tab_library: 'Library',
      tab_start: 'Start Screen',
      tab_reader: 'Native Reader',
      stage_zoom: 'Expand ↗',
      metric_1: 'Native executable with no heavy runtime or Electron',
      metric_2: 'Recognized extensions across e-books, comics & documents',
      metric_3: 'Compatible with Calibre libraries and metadata.db',
      metric_4_val: '4 views',
      metric_4: 'List, Cover Grid, Logarithmic Bookshelf & Cover Browser',
      feat_kicker: 'Built for collectors and serious readers',
      feat_title: 'Full editorial studio power, without the legacy sluggishness',
      feat_lead:
        'Written from scratch in Rust with bundled SQLite and direct GPU rendering so browsing thousands of books feels as instant as opening a note.',
      f1_title: 'Zero freezes on OneDrive & NAS',
      f1_desc:
        'Opening a library reads only metadata.db on a background thread without crawling thousands of remote folders. Covers stream asynchronously with a fast local SSD thumbnail cache.',
      f2_title: 'Start screen & recent libraries',
      f2_desc:
        'Automatically tracks the path, date, and book count of every library you open. Jump between collections in one click or initialize a new SQLite library in seconds.',
      f3_title: 'Multi-chapter native reader',
      f3_desc:
        'Read full multi-chapter EPUBs with ToC, virtualized multi-page PDFs, CBZ comics, and MOBI, AZW3, DOC, DOCX, ODT, FB2, and RTF files right inside the app.',
      f4_title: 'Advanced search & full-text lookup',
      f4_desc:
        'Filter instantaneously with Calibre boolean queries (author:, tag:, rating:>=4, format:epub), virtual libraries, and full-text passage search.',
      f5_title: 'Converter, ePub editor & SQLite repair',
      f5_desc:
        'Convert between EPUB, PDF, HTML, Markdown, and TXT, tweak XHTML/CSS and ToC, rescan orphan folders, and safely repair broken SQLite databases from metadata.opf.',
      f6_title: 'Local HTTP & OPDS server',
      f6_desc:
        'Share your library over your local network in one click to browse and download books directly from your Kobo, Kindle, tablet, or phone.',
      gal_kicker: 'Real FerriShelves v1.0 screenshots',
      gal_title: 'A modern, crisp, cohesive interface from end to end',
      gal_lead: 'Click any screenshot to inspect every detail at full resolution.',
      shot_badge: 'Inspect full size',
      s1_title: 'Main Library & Book Inspector',
      s1_desc:
        'Tag browser and virtual libraries on the left, instant sortable catalog in the center, and a rich inspector with cover art, clickable star ratings, and direct format launch.',
      s2_title: 'Start screen with recent libraries',
      s2_desc:
        'Jump straight back to recent library locations with path, date, and book count, open Calibre folders with Ctrl+O, or explore any of the four studio views.',
      s3_title: 'Distraction-free native reader',
      s3_desc:
        'Continuous multi-chapter reading with sidebar table of contents, bookmarks, in-document search, and 4 typographic themes (Obsidian, Warm Sepia, Crisp Paper, Midnight).',
      fmt_kicker: 'Broad format support',
      fmt_title: 'Your books, comics, and documents in one place',
      fmt_lead: 'Filter by category to explore natively supported formats.',
      flt_all: 'All',
      flt_ebook: 'E-Books',
      flt_doc: 'Documents',
      flt_comic: 'Comics',
      flt_convert: 'Conversion',
      perf_kicker: 'Native engineering',
      perf_title: 'Why choose a pure Rust desktop studio',
      th_aspect: 'Feature',
      th_fs: 'FerriShelves (Native Rust)',
      th_other: 'Legacy / Electron managers',
      r1_k: 'Distribution size',
      r1_fs: '~18 MB (8 MB compressed)',
      r1_o: '150 – 450 MB',
      r2_k: 'OneDrive / network folder loading',
      r2_fs: 'Background SQLite-only load',
      r2_o: 'UI stalls from per-file network stats',
      r3_k: 'User interface',
      r3_fs: 'Direct GPU rendering (60+ FPS)',
      r3_o: 'Heavy DOM or dated widgets',
      r4_k: 'Data compatibility',
      r4_fs: 'Reads & writes Calibre metadata.db',
      r4_o: 'Proprietary or tightly coupled DB',
      r5_k: 'Privacy',
      r5_fs: '100% local, zero telemetry or accounts',
      r5_o: 'Varies',
      cta_kicker: 'Ready to use today',
      cta_title: 'Upgrade your e-book library with FerriShelves',
      cta_desc:
        'Compiled without debug symbols and with full LTO optimizations. Open your existing Calibre folder with zero migration or duplication.',
      cta_btn: 'Download for Linux x86_64 (.tar.gz)',
      cta_meta: 'v1.0.0 · Linux, Windows & macOS · 100% local',
      footer_tagline: '· Native Rust e-book library studio',
      footer_home: 'Home',
      lb_prev: '← Previous',
      lb_next: 'Next →',
      lb_close: 'Close',
      shots: [
        {
          id: 'library',
          title: 'Main Library & Book Inspector',
          src: 'assets/library.png',
          alt: 'FerriShelves main library view showing tag browser, sortable book table, and book inspector',
          caption:
            'Primary workspace with virtual libraries, instant search filters, sortable table, and metadata & format inspector.',
        },
        {
          id: 'start',
          title: 'Start Screen & Recent Libraries',
          src: 'assets/start.png',
          alt: 'FerriShelves start screen with blue navigation rail, quick actions, and recent libraries list',
          caption:
            'Instant access to recent library locations with path, date, and book count, plus visual workspace previews.',
        },
        {
          id: 'reader',
          title: 'Multi-Chapter Native Reader',
          src: 'assets/reader.png',
          alt: 'FerriShelves built-in native reader displaying an EPUB with chapter sidebar and notes',
          caption:
            'Smooth EPUB, PDF, and CBZ reading with sidebar table of contents, bookmarks, in-document search, and 4 typographic themes.',
        },
      ],
    },
  };

  let currentLang = 'es';
  let currentHeroIndex = 0;
  let lightboxIndex = 0;

  function resolveInitialLang() {
    const urlLang = new URLSearchParams(window.location.search).get('lang')?.toLowerCase();
    if (urlLang && TRANSLATIONS[urlLang]) return urlLang;
    try {
      const saved = localStorage.getItem('ferrishelves-lang');
      if (saved && TRANSLATIONS[saved]) return saved;
    } catch {}
    const nav = (navigator.language || 'es').toLowerCase();
    if (nav.startsWith('ca')) return 'ca';
    if (nav.startsWith('es')) return 'es';
    return 'en';
  }

  function currentShots() {
    return TRANSLATIONS[currentLang].shots;
  }

  // 1. Two-state theme toggle (Modern Web Guidance: system default vs explicit override)
  const metaScheme = document.querySelector('meta[name="color-scheme"]');
  const themeToggle = document.getElementById('theme-toggle');
  const darkQuery = window.matchMedia('(prefers-color-scheme: dark)');

  function readStoredScheme() {
    try {
      return localStorage.getItem('color-scheme');
    } catch {
      return null;
    }
  }

  function applyScheme(value) {
    if (metaScheme) {
      metaScheme.content = value ?? 'light dark';
    }
  }

  if (themeToggle) {
    themeToggle.addEventListener('click', () => {
      const stored = readStoredScheme();
      const systemScheme = darkQuery.matches ? 'dark' : 'light';
      const renderedScheme = stored ?? systemScheme;
      const target = renderedScheme === 'dark' ? 'light' : 'dark';

      try {
        if (target === systemScheme) {
          localStorage.removeItem('color-scheme');
          applyScheme(null);
        } else {
          localStorage.setItem('color-scheme', target);
          applyScheme(target);
        }
      } catch {
        applyScheme(target);
      }
    });
  }

  window.addEventListener('storage', (e) => {
    if (e.key === 'color-scheme') {
      applyScheme(e.newValue);
    }
    if (e.key === 'ferrishelves-lang' && e.newValue && TRANSLATIONS[e.newValue]) {
      applyLanguage(e.newValue, false);
    }
  });

  // 2. Hero interactive screenshot tabs
  const heroImg = document.getElementById('hero-shot-img');
  const heroCaption = document.getElementById('hero-shot-caption');
  const stageTabs = document.querySelectorAll('.stage-tab');

  function selectHeroShot(index) {
    const shots = currentShots();
    const shot = shots[index];
    if (!shot || !heroImg || !heroCaption) return;
    currentHeroIndex = index;
    heroImg.src = shot.src;
    heroImg.alt = shot.alt;
    heroCaption.textContent = shot.caption;
    stageTabs.forEach((tab, i) => {
      const active = i === index;
      tab.classList.toggle('is-active', active);
      tab.setAttribute('aria-selected', String(active));
    });
  }

  stageTabs.forEach((tab, idx) => {
    tab.addEventListener('click', () => selectHeroShot(idx));
  });

  // 3. Native <dialog> lightbox with Prev/Next and closedby="any" fallback
  const lightbox = document.getElementById('lightbox');
  const lbTitle = document.getElementById('lightbox-title');
  const lbImg = document.getElementById('lightbox-img');
  const lbCaption = document.getElementById('lightbox-caption');
  const lbPrev = document.getElementById('lightbox-prev');
  const lbNext = document.getElementById('lightbox-next');

  function renderLightbox(index) {
    const shots = currentShots();
    lightboxIndex = (index + shots.length) % shots.length;
    const shot = shots[lightboxIndex];
    if (lbTitle) lbTitle.textContent = shot.title;
    if (lbImg) {
      lbImg.src = shot.src;
      lbImg.alt = shot.alt;
    }
    if (lbCaption) lbCaption.textContent = shot.caption;
  }

  function openLightbox(index) {
    if (!lightbox) return;
    renderLightbox(index);
    if (!lightbox.open) {
      lightbox.showModal();
    }
  }

  document.getElementById('hero-stage-trigger')?.addEventListener('click', () => {
    openLightbox(currentHeroIndex);
  });
  document.getElementById('hero-zoom-btn')?.addEventListener('click', () => {
    openLightbox(currentHeroIndex);
  });

  document.querySelectorAll('[data-lightbox-index]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const idx = Number(btn.getAttribute('data-lightbox-index')) || 0;
      openLightbox(idx);
    });
  });

  lbPrev?.addEventListener('click', () => renderLightbox(lightboxIndex - 1));
  lbNext?.addEventListener('click', () => renderLightbox(lightboxIndex + 1));

  lightbox?.addEventListener('keydown', (e) => {
    if (e.key === 'ArrowLeft') renderLightbox(lightboxIndex - 1);
    if (e.key === 'ArrowRight') renderLightbox(lightboxIndex + 1);
  });

  if (lightbox && !('closedBy' in HTMLDialogElement.prototype)) {
    const outside = (e, dialog) => {
      const r = dialog.getBoundingClientRect();
      return (
        e.clientX < r.left ||
        e.clientX > r.right ||
        e.clientY < r.top ||
        e.clientY > r.bottom
      );
    };
    let pressedOutside = false;
    lightbox.addEventListener('pointerdown', (e) => {
      pressedOutside = outside(e, lightbox);
    });
    lightbox.addEventListener('pointerup', (e) => {
      if (pressedOutside && outside(e, lightbox)) {
        lightbox.close();
      }
    });
  }

  // 4. Interactive format category filter
  const filterButtons = document.querySelectorAll('.filter-pill');
  const formatItems = document.querySelectorAll('#format-cloud li');

  filterButtons.forEach((btn) => {
    btn.addEventListener('click', () => {
      const filter = btn.getAttribute('data-filter') || 'all';
      filterButtons.forEach((b) => b.classList.toggle('is-active', b === btn));
      formatItems.forEach((item) => {
        const cats = (item.getAttribute('data-cats') || '').split(' ');
        const match = filter === 'all' || cats.includes(filter);
        item.classList.toggle('is-dim', !match);
      });
    });
  });

  // 5. Multilingual i18n engine (ES / CA / EN)
  const langButtons = document.querySelectorAll('.lang-btn');
  const metaDesc = document.querySelector('meta[name="description"]');

  function applyLanguage(lang, persist = true) {
    const dict = TRANSLATIONS[lang];
    if (!dict) return;
    currentLang = lang;
    document.documentElement.lang = lang;
    document.title = dict.page_title;
    if (metaDesc) metaDesc.setAttribute('content', dict.page_desc);

    document.querySelectorAll('[data-i18n]').forEach((el) => {
      const key = el.getAttribute('data-i18n');
      if (key && typeof dict[key] === 'string') {
        el.textContent = dict[key];
      }
    });

    document.querySelectorAll('[data-i18n-aria]').forEach((el) => {
      const key = el.getAttribute('data-i18n-aria');
      if (key && typeof dict[key] === 'string') {
        el.setAttribute('aria-label', dict[key]);
      }
    });

    document.querySelectorAll('[data-i18n-title]').forEach((el) => {
      const key = el.getAttribute('data-i18n-title');
      if (key && typeof dict[key] === 'string') {
        el.setAttribute('title', dict[key]);
      }
    });

    langButtons.forEach((btn) => {
      const active = btn.getAttribute('data-lang') === lang;
      btn.classList.toggle('is-active', active);
      btn.setAttribute('aria-pressed', String(active));
    });

    // Update gallery image alt texts & active hero/lightbox captions
    document.querySelectorAll('[data-lightbox-index] img').forEach((img, idx) => {
      if (dict.shots[idx]) {
        img.alt = dict.shots[idx].alt;
      }
    });
    selectHeroShot(currentHeroIndex);
    if (lightbox?.open) {
      renderLightbox(lightboxIndex);
    }

    if (persist) {
      try {
        localStorage.setItem('ferrishelves-lang', lang);
      } catch {}
    }
  }

  langButtons.forEach((btn) => {
    btn.addEventListener('click', () => {
      const lang = btn.getAttribute('data-lang');
      if (lang) applyLanguage(lang, true);
    });
  });

  applyLanguage(resolveInitialLang(), false);
})();
