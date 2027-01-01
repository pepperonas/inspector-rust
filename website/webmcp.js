// WebMCP tools: lets an AI agent in the browser ask this page for facts and actions directly.
// Only registered where the browser offers `modelContext`.
(function () {
  'use strict';

  var mc = (typeof document !== 'undefined' && document.modelContext) ||
    (typeof navigator !== 'undefined' && navigator.modelContext);
  if (!mc || typeof mc.registerTool !== 'function') return;

  var FACTS = {
    "name": "Inspector Rust",
    "summary": "Free, open-source (MIT) desktop utility for macOS, Windows and Linux by celox.io. Ctrl+Space opens a popup with an AES-256-GCM encrypted clipboard history, a text expander, and 86 search-bar commands — calculator, converters, live translation, weather, screenshots with OCR and annotation, screen recording, inline media trimmer with audio extraction, hotkey dictation at cursor, colour picker, system and audio tools, Android/ADB toolkit, local music generation and approval-gated AI tasks (Claude, Gemini or ChatGPT). Local SQLite database, no account, no telemetry.",
    "requirements": {
      "macos": "macOS 11+ · Apple silicon",
      "windows": "Windows 10/11 · x64 · installer",
      "windows-exe": "Windows 10/11 · x64 · no install",
      "linux-deb": "Ubuntu 24.04+ / Debian 13 · x86-64",
      "linux-appimage": "Linux x86-64"
    },
    "platforms": ["macOS", "Windows", "Linux"],
    "features": [
      "Searchable clipboard history for text, images, files and rich text, with pins, notes, lineage rails and offline background cutout",
      "Text expander with abbreviations, hotkeys and placeholders for date, clipboard and cursor",
      "86 search-bar commands, each with built-in help (append ? to any command)",
      "Calculator, unit, currency and base converter, live translation",
      "Screenshots with annotation editor, screen region OCR, screen recording with editor and MP4/GIF export (macOS), inline media trimmer with audio extraction",
      "Hotkey dictation at cursor with AI polish, local on-device music generation, approval-gated AI tasks (Claude, Gemini or ChatGPT)",
      "Colour picker with magnifier, QR codes (PNG and 3D STL), password generator, encrypted 2FA TOTP codes, Markdown to paginated A4 PDF",
      "System tools: brightness, audio output, Bluetooth, disk rings, cache clean-up, process killer, live stats, network map, macOS window snapping and cursor wrap, Android/ADB toolkit",
      "Local SQLite database with AES-256-GCM encryption (binary BLOBs for images), OS keychain key, scheduled backups and encrypted folder sync; no account and no telemetry"
    ],
    "limits": [
      "macOS builds are not notarized and the Intel DMG has no on-device background removal; first launch requires one Terminal command.",
      "Some system features are macOS-only (network map, window snapping, cursor wrap, Force-Touch NoSpeaker).",
      "Under Linux/Wayland, global shortcuts may need to be bound in desktop environment settings."
    ],
    "targets": ["macos", "windows", "windows-exe", "linux-deb", "linux-appimage"],
    "signing": [],
    "links": {
      "page": "https://inspector-rust.celox.io/",
      "download": "https://inspector-rust.celox.io/download",
      "latest": "https://inspector-rust.celox.io/latest.json",
      "markdown": "https://inspector-rust.celox.io/index.md",
      "changelog": "https://inspector-rust.celox.io/changelog.md",
      "skill": "https://inspector-rust.celox.io/skills/get-inspector-rust/SKILL.md",
      "source": "https://github.com/pepperonas/inspector-rust",
      "licence": "https://github.com/pepperonas/inspector-rust/blob/main/LICENSE"
    }
  };
  var SITE = FACTS.links.page.replace(/\/$/, '');
  var LANGS = ['en', 'de', 'es', 'it', 'fr'];

  function latest(signal) {
    return fetch('/latest.json', { cache: 'no-cache', signal: signal }).then(function (r) {
      if (!r.ok) throw new Error('latest.json: HTTP ' + r.status);
      return r.json();
    });
  }
  function json(v) { return JSON.stringify(v, null, 2); }
  var READ = { readOnlyHint: true };

  var tools = [
    {
      name: 'get_app_facts',
      description: 'What Inspector Rust is: summary, requirements, supported platforms, features, limits and links.',
      inputSchema: { type: 'object', properties: {}, additionalProperties: false },
      annotations: READ,
      execute: function () { return Promise.resolve(json(FACTS)); }
    },
    {
      name: 'get_latest_release',
      description: 'The newest release of Inspector Rust: version, publication date, release notes URL and every file with download URL, size and SHA-256.',
      inputSchema: { type: 'object', properties: {}, additionalProperties: false },
      annotations: READ,
      execute: function (_input, opts) {
        return latest(opts && opts.signal).then(function (d) {
          return json({ version: d.version, published: d.published, notes: d.notes, assets: d.assets || [] });
        });
      }
    },
    {
      name: 'get_download_url',
      description: 'Direct download URL of the newest Inspector Rust file for a platform (macos, windows, windows-exe, linux-deb, linux-appimage), plus the stable link.',
      inputSchema: {
        type: 'object',
        properties: { platform: { type: 'string', enum: FACTS.targets, description: 'Target platform; default: macos.' } },
        additionalProperties: false
      },
      annotations: READ,
      execute: function (input, opts) {
        return latest(opts && opts.signal).then(function (d) {
          var assets = d.assets || [];
          var want = (input && input.platform) || (assets[0] && assets[0].target) || 'macos';
          var a = assets.filter(function (x) { return x.target === want; })[0] || assets[0];
          return json({ version: d.version, platform: a.target, file: a.name, url: a.url, size: a.size,
            stable_link: SITE + '/download/' + a.target });
        });
      }
    },
    {
      name: 'get_checksums',
      description: 'SHA-256 checksums for every file of the newest Inspector Rust release.',
      inputSchema: { type: 'object', properties: {}, additionalProperties: false },
      annotations: READ,
      execute: function (_input, opts) {
        return latest(opts && opts.signal).then(function (d) {
          var assets = d.assets || [];
          return json({ version: d.version, files: assets.map(function (a) { return { name: a.name, sha256: a.sha256 }; }), signing: FACTS.signing });
        });
      }
    },
    {
      name: 'get_changelog',
      description: 'The most recent entries of the Inspector Rust changelog as Markdown.',
      inputSchema: {
        type: 'object',
        properties: { versions: { type: 'integer', minimum: 1, maximum: 10, description: 'How many versions (default 3).' } },
        additionalProperties: false
      },
      annotations: READ,
      execute: function (input, opts) {
        var n = Math.min(10, Math.max(1, (input && input.versions) || 3));
        return fetch('/changelog.md', { cache: 'no-cache', signal: opts && opts.signal }).then(function (r) {
          if (!r.ok) throw new Error('changelog.md: HTTP ' + r.status);
          return r.text();
        }).then(function (md) {
          var parts = md.split(/\n(?=## \[)/).slice(1).filter(function (s) { return !/^## \[Unreleased\]\s*$/.test(s.trim()); });
          return parts.slice(0, n).join('\n').trim();
        });
      }
    },
    {
      name: 'set_page_language',
      description: 'Show this page in another language (English, German, Spanish, Italian or French).',
      inputSchema: {
        type: 'object',
        properties: { language: { type: 'string', enum: LANGS, description: 'ISO 639-1 code.' } },
        required: ['language'],
        additionalProperties: false
      },
      annotations: { readOnlyHint: false },
      execute: function (input) {
        if (LANGS.indexOf(input.language) < 0) throw new Error('unsupported language: ' + input.language);
        if (typeof window.SITE_setLanguage === 'function') window.SITE_setLanguage(input.language);
        return Promise.resolve('Page language set to ' + input.language + '.');
      }
    }
  ];

  tools.forEach(function (t) {
    try { mc.registerTool(t); } catch (e) { /* skip unsupported WebMCP shape */ }
  });
})();
