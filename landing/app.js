(() => {
  const SHOTS = [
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
  ];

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
  });

  // 2. Hero interactive screenshot tabs
  let currentHeroIndex = 0;
  const heroImg = document.getElementById('hero-shot-img');
  const heroCaption = document.getElementById('hero-shot-caption');
  const stageTabs = document.querySelectorAll('.stage-tab');

  function selectHeroShot(index) {
    const shot = SHOTS[index];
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
  let lightboxIndex = 0;

  function renderLightbox(index) {
    lightboxIndex = (index + SHOTS.length) % SHOTS.length;
    const shot = SHOTS[lightboxIndex];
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

  // Progressive-enhancement fallback for closedby="any" on browsers without native support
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
})();
