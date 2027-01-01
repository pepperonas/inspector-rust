// Inspector Rust — celox product page controller (v10).
// Handles theme toggle, 5-language i18n, latest.json platform detection,
// gallery category tabs & lightbox, xattr copy button, feature filter,
// deep-link accordion opening, MIT licence and Easter eggs dialogs.
(function () {
  'use strict';

  var I18N = window.SITE_I18N || {};
  var LANGS = ['en', 'de', 'es', 'it', 'fr'];
  var LANG_KEY = 'inspector-rust-lang';
  var THEME_KEY = 'ir-theme';
  var ASSET_URL = /^https:\/\/(github\.com\/pepperonas\/inspector\-rust\/releases\/download\/|inspector\-rust\.celox\.io\/files\/)/;

  var EN = {};
  var nodes = document.querySelectorAll('[data-i18n]');
  var altNodes = document.querySelectorAll('[data-i18n-alt]');
  var ariaNodes = document.querySelectorAll('[data-i18n-aria]');
  var phNodes = document.querySelectorAll('[data-i18n-placeholder]');
  var langBtn = document.getElementById('lang-btn');
  var langMenu = document.getElementById('lang-menu');
  var langItems = langMenu ? Array.prototype.slice.call(langMenu.querySelectorAll('[data-lang]')) : [];
  var LANG_NAMES = { en: 'English', de: 'Deutsch', es: 'Español', it: 'Italiano', fr: 'Français' };
  var release = null;
  var chosen = null;

  function store(k, v) { try { localStorage.setItem(k, v); } catch (e) { /* private mode */ } }
  function load(k) { try { return localStorage.getItem(k); } catch (e) { return null; } }

  function t(key, fallback) {
    var d = I18N[current] || {};
    return d[key] || EN[key] || fallback;
  }

  // ---- Theme toggle (light default, celox dark alternate)
  (function () {
    var btn = document.getElementById('theme-toggle');
    if (!btn) return;
    function sync() {
      var dark = document.documentElement.getAttribute('data-theme') === 'dark';
      btn.setAttribute('aria-pressed', String(dark));
    }
    btn.addEventListener('click', function () {
      var next = document.documentElement.getAttribute('data-theme') === 'dark' ? 'light' : 'dark';
      document.documentElement.setAttribute('data-theme', next);
      store(THEME_KEY, next);
      sync();
    });
    sync();
  })();

  // ---- i18n
  function apply(lang) {
    var dict = I18N[lang] || {};
    nodes.forEach(function (n) {
      var k = n.getAttribute('data-i18n');
      if (!(k in EN)) EN[k] = n.innerHTML;
      n.innerHTML = dict[k] || EN[k];
    });
    altNodes.forEach(function (n) {
      var k = n.getAttribute('data-i18n-alt');
      if (!(k in EN)) EN[k] = n.getAttribute('alt');
      n.setAttribute('alt', dict[k] || EN[k]);
    });
    ariaNodes.forEach(function (n) {
      var k = n.getAttribute('data-i18n-aria');
      if (!(k in EN)) EN[k] = n.getAttribute('aria-label');
      n.setAttribute('aria-label', dict[k] || EN[k]);
    });
    phNodes.forEach(function (n) {
      var k = n.getAttribute('data-i18n-placeholder');
      if (!(k + '#ph' in EN)) EN[k + '#ph'] = n.getAttribute('placeholder');
      n.setAttribute('placeholder', dict[k] || EN[k + '#ph']);
    });
    document.documentElement.lang = lang;
    showLang(lang);
    renderMeta();
    if (typeof window.SITE_refreshCmdDemo === 'function') window.SITE_refreshCmdDemo();
  }

  function fromBrowser() {
    var list = navigator.languages && navigator.languages.length ? navigator.languages : [navigator.language || 'en'];
    for (var i = 0; i < list.length; i++) {
      var code = String(list[i]).toLowerCase().slice(0, 2);
      if (LANGS.indexOf(code) >= 0) return code;
    }
    return 'en';
  }

  function showLang(lang) {
    var flag = document.getElementById('lang-flag');
    var code = document.getElementById('lang-code');
    if (flag) flag.className = 'flag flag-' + lang;
    if (code) code.textContent = lang.toUpperCase();
    if (langBtn) langBtn.setAttribute('aria-label', 'Language: ' + LANG_NAMES[lang]);
    langItems.forEach(function (li) { li.setAttribute('aria-selected', String(li.getAttribute('data-lang') === lang)); });
  }

  var activeIndex = 0;
  function setActive(i) {
    if (!langItems.length) return;
    activeIndex = (i + langItems.length) % langItems.length;
    langItems.forEach(function (li, n) { li.classList.toggle('active', n === activeIndex); });
    langMenu.setAttribute('aria-activedescendant', langItems[activeIndex].id);
  }
  function openMenu() {
    langMenu.hidden = false;
    langBtn.setAttribute('aria-expanded', 'true');
    setActive(LANGS.indexOf(current));
    langMenu.focus();
  }
  function closeMenu(refocus) {
    if (!langMenu || langMenu.hidden) return;
    langMenu.hidden = true;
    langBtn.setAttribute('aria-expanded', 'false');
    if (refocus) langBtn.focus();
  }
  function choose(lang) {
    closeMenu(true);
    if (lang === current) return;
    current = lang;
    store(LANG_KEY, current);
    apply(current);
  }
  window.SITE_setLanguage = function (lang) {
    if (LANGS.indexOf(lang) < 0 || lang === current) return;
    current = lang;
    store(LANG_KEY, current);
    apply(current);
  };

  if (langBtn && langMenu) {
    langBtn.addEventListener('click', function () { if (langMenu.hidden) openMenu(); else closeMenu(true); });
    langBtn.addEventListener('keydown', function (e) {
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); openMenu(); }
    });
    langMenu.addEventListener('keydown', function (e) {
      if (e.key === 'ArrowDown') { e.preventDefault(); setActive(activeIndex + 1); }
      else if (e.key === 'ArrowUp') { e.preventDefault(); setActive(activeIndex - 1); }
      else if (e.key === 'Home') { e.preventDefault(); setActive(0); }
      else if (e.key === 'End') { e.preventDefault(); setActive(langItems.length - 1); }
      else if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); choose(langItems[activeIndex].getAttribute('data-lang')); }
      else if (e.key === 'Escape' || e.key === 'Tab') { closeMenu(e.key === 'Escape'); }
    });
    langItems.forEach(function (li, n) {
      li.addEventListener('click', function () { choose(li.getAttribute('data-lang')); });
      li.addEventListener('mousemove', function () { if (n !== activeIndex) setActive(n); });
    });
    document.addEventListener('click', function (e) {
      var wrap = document.getElementById('lang');
      if (!langMenu.hidden && wrap && !wrap.contains(e.target)) closeMenu(false);
    });
  }

  var saved = load(LANG_KEY);
  var current = LANGS.indexOf(saved) >= 0 ? saved : fromBrowser();
  if (current !== 'en') apply(current);
  else showLang('en');

  // ---- latest.json platform-aware downloads
  function mb(bytes) {
    try { return (bytes / 1048576).toLocaleString(current, { minimumFractionDigits: 1, maximumFractionDigits: 1 }) + ' MB'; }
    catch (e) { return (bytes / 1048576).toFixed(1) + ' MB'; }
  }
  function date(iso) {
    try { return new Date(iso).toLocaleDateString(current === 'en' ? 'en-GB' : current, { day: 'numeric', month: 'short', year: 'numeric' }); }
    catch (e) { return ''; }
  }
  function detectTarget(assets) {
    var ids = assets.map(function (a) { return a.target; });
    var ua = (navigator.userAgent || '').toLowerCase();
    var plat = ((navigator.userAgentData && navigator.userAgentData.platform) || navigator.platform || '').toLowerCase();
    var guess =
      /android/.test(ua) ? 'android' :
      /iphone|ipad|ipod/.test(ua) ? 'ios' :
      /mac/.test(plat) || /macintosh|mac os x/.test(ua) ? 'macos' :
      /win/.test(plat) || /windows/.test(ua) ? 'windows' :
      /linux/.test(plat) || /linux/.test(ua) ? 'linux' : '';
    if (guess && ids.indexOf(guess) >= 0) return guess;
    for (var i = 0; i < ids.length; i++) if (guess && ids[i].indexOf(guess) === 0) return ids[i];
    return ids[0];
  }
  function renderMeta() {
    if (!release || !chosen) return;
    var metaText = [release.version, mb(chosen.size), date(release.published), chosen.requirement].filter(Boolean).join(' · ');
    var metaEl = document.getElementById('dl-meta');
    if (metaEl) metaEl.textContent = metaText;
    var labelText = t('dl.' + chosen.target, chosen.label);
    ['dl-label', 'dl-label-2'].forEach(function (id) {
      var el = document.getElementById(id);
      if (el) el.textContent = labelText;
    });
    ['dl', 'dl-2'].forEach(function (id) {
      var el = document.getElementById(id);
      if (el) el.href = chosen.url;
    });
    var others = document.getElementById('dl-others');
    if (others) {
      others.innerHTML = '';
      release.assets.forEach(function (a) {
        if (a === chosen) return;
        var li = document.createElement('li');
        var link = document.createElement('a');
        link.href = a.url;
        link.textContent = t('dl.short.' + a.target, a.short || a.target) + ' ';
        var small = document.createElement('small');
        small.textContent = mb(a.size);
        link.appendChild(small);
        li.appendChild(link);
        others.appendChild(li);
      });
    }
    var sums = document.getElementById('checksums');
    if (sums) {
      sums.innerHTML = '';
      release.assets.forEach(function (a) {
        if (!a.sha256) return;
        var dt = document.createElement('dt'); dt.textContent = a.name;
        var dd = document.createElement('dd'); var code = document.createElement('code'); code.textContent = a.sha256;
        dd.appendChild(code); sums.appendChild(dt); sums.appendChild(dd);
      });
    }
  }

  fetch('latest.json', { cache: 'no-cache' })
    .then(function (r) { return r.ok ? r.json() : null; })
    .then(function (d) {
      if (!d || !Array.isArray(d.assets) || !d.assets.length) return;
      d.assets = d.assets.filter(function (a) { return ASSET_URL.test(a.url || ''); });
      if (!d.assets.length) return;
      release = d;
      var id = detectTarget(d.assets);
      chosen = d.assets.filter(function (a) { return a.target === id; })[0];
      renderMeta();
    })
    .catch(function () { /* fallback links stay /download */ });

  // ---- Copy macOS xattr command
  (function () {
    var btn = document.getElementById('copy-xattr');
    var code = document.getElementById('xattr-cmd');
    if (!btn || !code) return;
    var timer = null;
    btn.addEventListener('click', function () {
      var text = code.textContent.trim();
      var done = function () {
        btn.textContent = t('copy.done', 'Copied');
        clearTimeout(timer);
        timer = setTimeout(function () { btn.textContent = t('copy.btn', 'Copy'); }, 1800);
      };
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(text).then(done).catch(done);
      } else {
        done();
      }
    });
  })();

  // ---- Interactive search-bar command showcase
  (function () {
    var pills = Array.prototype.slice.call(document.querySelectorAll('.cmd-pill'));
    var inputView = document.getElementById('cmd-input-view');
    var outEl = document.getElementById('cmd-result-out');
    var descEl = document.getElementById('cmd-result-desc');
    if (!pills.length || !inputView || !outEl || !descEl) return;

    var FALLBACK = {
      cv: { out: '92.40 EUR · 79.10 GBP · 86.30 CHF · 0.0011 BTC', desc: 'Live ECB rates, crypto & 14 unit categories — Enter copies any row.' },
      tren: { out: 'Good morning', desc: 'Translates live while you type (tren, trde, tr …). Enter copies the translation.' },
      '2pdf': { out: 'README.pdf (A4 · syntax highlight · KaTeX · Mermaid)', desc: 'Turns Markdown into paginated A4 PDF right next to the source file — never overwrites.' },
      trim: { out: 'clip-trim.mp4  |  clip-audio.m4a', desc: 'Loads the selected Finder file with waveform, lossless/accurate cut and one-click M4A audio extract.' },
      task: { out: 'Script generated · awaiting your approval', desc: 'Describe an automation in plain words; Claude, Gemini or ChatGPT writes it and it runs only once approved.' },
      music: { out: '3 local variants · −14 LUFS · seamless WAV loop', desc: 'Generates music on-device (Apple Silicon) with prompt or template analysis and licence receipt.' },
      snitch: { out: '14 active apps · live world traffic map', desc: 'Shows which processes connect to which servers in real time (macOS).' },
      pwgen: { out: 'K9#mP2$vL8@qR4!xW7&nT5^z', desc: 'Cryptographic passwords in 4 styles (random, alphanumeric, words, leet) straight to clipboard.' },
      qr: { out: 'QR PNG · 3D-printable STL', desc: 'Instant QR code from any text or URL — copy, save as PNG or export as 3D STL.' },
      weather: { out: 'Berlin · 14 °C · next 12 h & 5-day forecast', desc: 'Current weather, hourly trend and 5-day outlook for any city right in the popup.' }
    };

    var activeCmd = 'cv';
    function renderCmd(cmdId) {
      activeCmd = cmdId;
      pills.forEach(function (p) {
        var match = p.getAttribute('data-cmd') === cmdId;
        p.setAttribute('aria-pressed', String(match));
        if (match) inputView.textContent = p.getAttribute('data-query') || cmdId;
      });
      var fb = FALLBACK[cmdId] || FALLBACK.cv;
      outEl.textContent = t('cmd.ex.' + cmdId + '.out', fb.out);
      descEl.textContent = t('cmd.ex.' + cmdId + '.desc', fb.desc);
    }

    pills.forEach(function (p) {
      p.addEventListener('click', function () { renderCmd(p.getAttribute('data-cmd')); });
    });
    window.SITE_refreshCmdDemo = function () { renderCmd(activeCmd); };
    renderCmd(activeCmd);
  })();

  // ---- Curated gallery category tabs + Lightbox
  (function () {
    var tabs = Array.prototype.slice.call(document.querySelectorAll('.gal-tab'));
    var shots = Array.prototype.slice.call(document.querySelectorAll('.shot-grid .shot'));
    function selectCat(cat) {
      tabs.forEach(function (b) { b.setAttribute('aria-selected', String(b.getAttribute('data-cat') === cat)); });
      shots.forEach(function (fig) {
        var match = cat === 'all' || fig.getAttribute('data-cat') === cat;
        fig.hidden = !match;
      });
    }
    tabs.forEach(function (b) {
      b.addEventListener('click', function () { selectCat(b.getAttribute('data-cat')); });
    });

    var view = document.getElementById('shot-view');
    if (!view || typeof view.showModal !== 'function') return;
    var img = document.getElementById('shot-view-img');
    var webp = document.getElementById('shot-view-webp');
    var title = document.getElementById('shot-view-title');
    var text = document.getElementById('shot-view-text');
    document.querySelectorAll('.shot-open').forEach(function (b) {
      b.addEventListener('click', function () {
        var fig = b.closest('.shot');
        var small = b.querySelector('img');
        var source = b.querySelector('source');
        webp.srcset = source ? source.srcset : '';
        img.src = small.currentSrc || small.src;
        img.alt = small.alt;
        title.innerHTML = fig.querySelector('figcaption h3').innerHTML;
        text.innerHTML = fig.querySelector('figcaption p').innerHTML;
        view.showModal();
      });
    });
    document.getElementById('shot-view-close').addEventListener('click', function () { view.close(); });
    closeOnBackdrop(view);
  })();

  // ---- Deep-link auto-open for .tiefe accordions (#all-features, #faq, #verify)
  function openHashTiefe() {
    var id = location.hash ? location.hash.slice(1) : '';
    if (!id) return;
    var el = document.getElementById(id);
    if (el && el.tagName === 'DETAILS') el.open = true;
  }
  window.addEventListener('hashchange', openHashTiefe);
  openHashTiefe();

  // ---- Dialog helpers
  function closeOnBackdrop(d) {
    d.addEventListener('click', function (e) {
      if (e.target !== d) return;
      var r = d.getBoundingClientRect();
      if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) d.close();
    });
  }

  var licence = document.getElementById('license');
  var licenceOpen = document.getElementById('license-open');
  if (licence && licenceOpen) {
    licenceOpen.addEventListener('click', function () {
      if (typeof licence.showModal === 'function') licence.showModal();
      else window.open('https://github.com/pepperonas/inspector-rust/blob/main/LICENSE', '_blank', 'noopener');
    });
    document.getElementById('license-close').addEventListener('click', function () { licence.close(); });
    closeOnBackdrop(licence);
  }

  // Also wire the secondary Hero Changelog button if present
  var clHero = document.getElementById('changelog-open-hero');
  var clMain = document.getElementById('changelog-open');
  if (clHero && clMain) {
    clHero.addEventListener('click', function () { clMain.click(); });
  }

  // ---- Easter eggs (700ms long press on copyright)
  (function () {
    var trigger = document.getElementById('egg-trigger');
    var eggs = document.getElementById('eggs');
    if (!trigger || !eggs || typeof eggs.showModal !== 'function') return;
    var timer = null;
    function cancel() { if (timer) { clearTimeout(timer); timer = null; } }
    trigger.addEventListener('pointerdown', function (e) {
      if (e.button !== 0) return;
      cancel();
      timer = setTimeout(function () { timer = null; eggs.showModal(); }, 700);
    });
    ['pointerup', 'pointerleave', 'pointercancel'].forEach(function (ev) { trigger.addEventListener(ev, cancel); });
    trigger.addEventListener('contextmenu', function (e) { e.preventDefault(); });
    document.getElementById('eggs-close').addEventListener('click', function () { eggs.close(); });
    closeOnBackdrop(eggs);
  })();

  // ---- Feature catalogue filter + Expand/Collapse all
  (function () {
    var list = document.getElementById('fc-list');
    if (!list) return;
    var areas = Array.prototype.slice.call(list.querySelectorAll('details.fc-area'));
    var tools = document.querySelector('.fc-tools');
    if (!areas.length) { if (tools) tools.hidden = true; return; }
    var input = document.getElementById('fc-search');
    var toggle = document.getElementById('fc-toggle');
    var empty = document.getElementById('fc-empty');
    var savedState = null;

    // Start collapsed inside the expanded catalogue so 268 items stay scannable
    areas.forEach(function (d, idx) { d.open = idx === 0; });

    function setAll(open) { areas.forEach(function (d) { d.open = open; }); }
    function syncToggle() {
      var allOpen = areas.every(function (d) { return d.hidden || d.open; });
      toggle.querySelector('[data-i18n="fc.expand"]').hidden = allOpen;
      toggle.querySelector('[data-i18n="fc.collapse"]').hidden = !allOpen;
    }
    toggle.addEventListener('click', function () {
      setAll(!areas.every(function (d) { return d.hidden || d.open; }));
      syncToggle();
    });
    areas.forEach(function (d) { d.addEventListener('toggle', syncToggle); });

    input.addEventListener('input', function () {
      var terms = input.value.toLowerCase().split(/\s+/).filter(Boolean);
      if (terms.length && !savedState) savedState = areas.map(function (d) { return d.open; });
      var any = false;
      areas.forEach(function (d, i) {
        var hits = 0;
        d.querySelectorAll('li').forEach(function (li) {
          var text = li.textContent.toLowerCase();
          var ok = terms.every(function (term) { return text.indexOf(term) >= 0; });
          li.hidden = !ok;
          if (ok) hits++;
        });
        d.hidden = hits === 0;
        if (terms.length) d.open = hits > 0;
        else if (savedState) d.open = savedState[i];
        any = any || hits > 0;
      });
      if (!terms.length) savedState = null;
      empty.hidden = any;
      syncToggle();
    });
    syncToggle();
  })();

  var yearEl = document.getElementById('year');
  if (yearEl) yearEl.textContent = new Date().getFullYear();
})();
