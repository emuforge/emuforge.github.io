// Download boxes on an emulator's landing page: auto-selects the best build for the visitor's
// platform, keeps the Download button pointing at the selected file, and shows a per-platform
// RetroArch installation guide whenever a libretro core zip is selected.
//
// All text is set as textContent, never HTML, and URLs embedded in copyable install commands are
// restricted to GitHub release asset URLs.
'use strict';
(() => {
  const RELEASE_URL = /^https:\/\/github\.com\/[A-Za-z0-9._-]+\/[A-Za-z0-9._-]+\/releases\/download\/[A-Za-z0-9._~%-]+\/[A-Za-z0-9._~%-]+$/;
  const EMU_ID = /^[a-z][a-z0-9]{1,30}$/;

  const safeReleaseUrl = (url) => (typeof url === 'string' && RELEASE_URL.test(url) ? url : null);
  const safeId = (id) => (typeof id === 'string' && EMU_ID.test(id) ? id : 'emulator');

  // Detects the visitor's OS and architecture from navigator fields (and optional high-entropy hints).
  const detectPlatform = (info = {}) => {
    const ua = String(info.ua || '');
    const platform = String(info.platform || '');
    const uadPlatform = String(info.uadPlatform || '');
    const arch = String(info.arch || '').toLowerCase();
    const touchPoints = Number(info.maxTouchPoints || 0);

    if (uadPlatform === 'Android' || /android/i.test(ua)) {
      return {os: 'android', label: 'Android (ARM64)', prefs: ['android-arm64']};
    }
    if (/iphone|ipad|ipod/i.test(ua) || (platform === 'MacIntel' && touchPoints > 1)) {
      return {os: 'ios', label: 'iOS (ARM64)', prefs: ['ios-arm64']};
    }
    if (uadPlatform === 'Windows' || /win/i.test(platform) || /windows/i.test(ua)) {
      if (arch === 'arm' || /arm64|aarch64|woa/i.test(ua)) {
        return {os: 'windows', label: 'Windows (ARM64)', prefs: ['windows-arm64', 'windows-x86_64']};
      }
      return {os: 'windows', label: 'Windows (x86-64)', prefs: ['windows-x86_64']};
    }
    if (uadPlatform === 'macOS' || /mac/i.test(platform) || /macintosh|mac os x/i.test(ua)) {
      if (arch === 'arm') {
        return {os: 'macos', label: 'macOS (Apple silicon)', prefs: ['macos-arm64', 'macos-universal', 'macos-x86_64']};
      }
      if (arch === 'x86') {
        return {os: 'macos', label: 'macOS (Intel)', prefs: ['macos-x86_64', 'macos-universal']};
      }
      return {os: 'macos', label: 'macOS', prefs: ['macos-universal', 'macos-arm64', 'macos-x86_64']};
    }
    if (uadPlatform === 'Linux' || /linux|x11/i.test(platform) || /linux/i.test(ua)) {
      if (arch === 'arm' || /aarch64|arm64/i.test(ua)) {
        return {os: 'linux', label: 'Linux (ARM64)', prefs: ['linux-arm64', 'linux-x86_64']};
      }
      return {os: 'linux', label: 'Linux (x86-64)', prefs: ['linux-x86_64']};
    }
    return {os: 'unknown', label: '', prefs: []};
  };

  // Chooses the best option for a detected platform: frontend app first, then standalone, then core/RetroArch.
  const pickOption = (options, detected) => {
    if (!detected || !Array.isArray(detected.prefs) || !detected.prefs.length) return null;
    for (const kind of ['frontend', 'standalone', 'core', 'retroarch']) {
      for (const pref of detected.prefs) {
        const match = options.find((o) => o.kind === kind && o.platform === pref);
        if (match) return match;
      }
    }
    return null;
  };

  // Per-platform RetroArch installation guide. Segments are strings or {code: '...'} / {strong: '...'}.
  const retroArchGuide = (raOs, rawUrl, rawId) => {
    const url = safeReleaseUrl(rawUrl);
    const id = safeId(rawId);
    if (raOs === 'linux') {
      return {
        title: 'Install in RetroArch (Linux)',
        commandLabel: 'Quick install (terminal, auto-detects native, Flatpak, Snap and Steam RetroArch):',
        command: url
          ? `tmp=$(mktemp -d) && curl -fsSL "${url}" -o "$tmp/core.zip" && unzip -qo "$tmp/core.zip" -d "$tmp" && if [ -f "$tmp/install-retroarch.sh" ]; then sh "$tmp/install-retroarch.sh"; else mkdir -p ~/.config/retroarch/cores ~/.config/retroarch/info && cp "$tmp"/*_libretro.so ~/.config/retroarch/cores/ && cp "$tmp"/*_libretro.info ~/.config/retroarch/info/; fi && rm -rf "$tmp"`
          : null,
        steps: [
          ['From the downloaded zip: unzip it and run ', {code: './install-retroarch.sh'}, ' (or pass a custom folder: ', {code: './install-retroarch.sh /path/to/cores'}, ').'],
          ['Manual or RetroArch UI: copy ', {code: `${id}_libretro.so`}, ' into ', {code: '~/.config/retroarch/cores/'}, ' (Flatpak: ', {code: '~/.var/app/org.libretro.RetroArch/config/retroarch/cores/'}, ') and ', {code: `${id}_libretro.info`}, ' into the matching ', {code: 'info/'}, ' folder, or in RetroArch choose ', {strong: 'Main Menu > Load Core > Install or Restore a Core'}, '.'],
          ['Restart RetroArch if it is already running.'],
        ],
        note: ['Already have the standalone desktop build? You can also run ', {code: `${id} --install-libretro ~/.config/retroarch/cores`}, '.'],
      };
    }
    if (raOs === 'windows') {
      return {
        title: 'Install in RetroArch (Windows)',
        commandLabel: 'Quick install (PowerShell, auto-detects AppData, C:\\RetroArch-Win64, Scoop and Steam):',
        command: url
          ? `$t=Join-Path $env:TEMP ("emuforge-"+[guid]::NewGuid()); New-Item -ItemType Directory -Path $t|Out-Null; Invoke-WebRequest "${url}" -OutFile "$t\\core.zip"; Expand-Archive "$t\\core.zip" -DestinationPath $t -Force; if(Test-Path "$t\\install-retroarch.bat"){$env:EMUFORGE_NO_PAUSE="1"; & "$t\\install-retroarch.bat"}else{$d=if(Test-Path "C:\\RetroArch-Win64"){"C:\\RetroArch-Win64"}else{"$env:APPDATA\\RetroArch"}; New-Item -ItemType Directory -Force "$d\\cores","$d\\info"|Out-Null; Copy-Item "$t\\*_libretro.dll" "$d\\cores\\" -Force; Copy-Item "$t\\*_libretro.info" "$d\\info\\" -Force}; Remove-Item $t -Recurse -Force`
          : null,
        steps: [
          ['From the downloaded zip: extract it and double-click ', {code: 'install-retroarch.bat'}, ' (auto-detects standard, portable, Scoop and Steam RetroArch folders).'],
          ['Manual or RetroArch UI: copy ', {code: `${id}_libretro.dll`}, ' into your RetroArch ', {code: 'cores\\'}, ' folder (typically ', {code: '%APPDATA%\\RetroArch\\cores\\'}, ' or ', {code: 'C:\\RetroArch-Win64\\cores\\'}, ') and ', {code: `${id}_libretro.info`}, ' into ', {code: 'info\\'}, ', or in RetroArch choose ', {strong: 'Main Menu > Load Core > Install or Restore a Core'}, '.'],
          ['Restart RetroArch if it is already running.'],
        ],
        note: ['Already have the standalone Windows build? You can also run ', {code: `${id}.exe --install-libretro "%APPDATA%\\RetroArch\\cores"`}, '.'],
      };
    }
    if (raOs === 'macos') {
      return {
        title: 'Install in RetroArch (macOS)',
        commandLabel: 'Quick install (Terminal, installs into RetroArch and clears the download quarantine flag):',
        command: url
          ? `tmp=$(mktemp -d) && curl -fsSL "${url}" -o "$tmp/core.zip" && unzip -qo "$tmp/core.zip" -d "$tmp" && if [ -f "$tmp/install-retroarch.command" ]; then sh "$tmp/install-retroarch.command"; else d="$HOME/Library/Application Support/RetroArch"; mkdir -p "$d/cores" "$d/info" && cp "$tmp"/*_libretro.dylib "$d/cores/" && cp "$tmp"/*_libretro.info "$d/info/" && xattr -d com.apple.quarantine "$d/cores/"*_libretro.dylib 2>/dev/null || true; fi && rm -rf "$tmp"`
          : null,
        steps: [
          ['From the downloaded zip: unzip it and run ', {code: 'install-retroarch.command'}, ' (Control-click and choose Open the first time, or run ', {code: 'sh install-retroarch.command'}, ' in Terminal).'],
          ['Manual: copy ', {code: `${id}_libretro.dylib`}, ' to ', {code: '~/Library/Application Support/RetroArch/cores/'}, ' and ', {code: `${id}_libretro.info`}, ' to ', {code: '~/Library/Application Support/RetroArch/info/'}, '.'],
          ['If macOS blocks the unsigned core, allow it in ', {strong: 'System Settings > Privacy & Security'}, ' or run ', {code: `xattr -d com.apple.quarantine "$HOME/Library/Application Support/RetroArch/cores/${id}_libretro.dylib"`}, ', then restart RetroArch.'],
        ],
        note: null,
      };
    }
    if (raOs === 'android') {
      return {
        title: 'Install in RetroArch (Android)',
        commandLabel: null,
        command: null,
        steps: [
          ['Download the zip above and extract ', {code: `${id}_libretro_android.so`}, ' and ', {code: `${id}_libretro.info`}, ' with your file manager.'],
          ['Open RetroArch and go to ', {strong: 'Main Menu > Load Core > Install or Restore a Core'}, ', then select ', {code: `${id}_libretro_android.so`}, '. (RetroArch copies it into its private cores storage so Android allows loading it.)'],
          ['Optional: copy ', {code: `${id}_libretro.info`}, ' into your RetroArch ', {code: 'info'}, ' folder (check ', {strong: 'Settings > Directory > Core Info'}, ' for the path) so RetroArch shows the core name and file extensions.'],
          ['Restart RetroArch if the core does not appear right away.'],
        ],
        note: null,
      };
    }
    return {
      title: 'Install in RetroArch',
      commandLabel: null,
      command: null,
      steps: [
        ['Unzip the archive and place the ', {code: `${id}_libretro`}, ' library in your RetroArch ', {code: 'cores'}, ' folder and ', {code: `${id}_libretro.info`}, ' in your RetroArch ', {code: 'info'}, ' folder.'],
        ['Restart RetroArch, or load the library via ', {strong: 'Main Menu > Load Core > Install or Restore a Core'}, '.'],
      ],
      note: null,
    };
  };

  const pure = {safeReleaseUrl, safeId, detectPlatform, pickOption, retroArchGuide};
  if (typeof document === 'undefined') {
    module.exports = pure;
    return;
  }

  // --- DOM helpers ---

  const el = (tag, attrs = {}, ...kids) => {
    const node = document.createElement(tag);
    for (const [k, v] of Object.entries(attrs)) {
      if (v !== null && v !== undefined && v !== false) node.setAttribute(k, v);
    }
    for (const kid of kids.flat(Infinity)) {
      if (kid !== null && kid !== undefined && kid !== false) node.append(kid);
    }
    return node;
  };

  const renderSegments = (parts) =>
    parts.map((p) => {
      if (typeof p === 'string') return p;
      if (p && typeof p.code === 'string') return el('code', {}, p.code);
      if (p && typeof p.strong === 'string') return el('strong', {}, p.strong);
      return '';
    });

  const copyText = (text, btn) => {
    const done = () => {
      btn.textContent = 'Copied';
      setTimeout(() => { btn.textContent = 'Copy'; }, 2000);
    };
    if (navigator.clipboard && typeof navigator.clipboard.writeText === 'function') {
      navigator.clipboard.writeText(text).then(done).catch(() => {});
    }
  };

  const renderRetroArch = (panel, opt, emulatorId) => {
    const guide = retroArchGuide(opt.dataset.raOs || '', opt.value, emulatorId);
    const kids = [el('h3', {}, guide.title)];
    if (guide.command) {
      if (guide.commandLabel) kids.push(el('p', {class: 'dl-ra-label'}, guide.commandLabel));
      const copyBtn = el('button', {type: 'button', class: 'dl-copy'}, 'Copy');
      copyBtn.addEventListener('click', () => copyText(guide.command, copyBtn));
      kids.push(el('div', {class: 'dl-cmd'}, el('pre', {class: 'run'}, el('code', {}, guide.command)), copyBtn));
    }
    if (guide.steps.length) {
      kids.push(el('ol', {class: 'dl-ra-steps'}, guide.steps.map((s) => el('li', {}, ...renderSegments(s)))));
    }
    if (guide.note) {
      kids.push(el('p', {class: 'dim dl-ra-note'}, ...renderSegments(guide.note)));
    }
    panel.replaceChildren(...kids);
    panel.hidden = false;
  };

  const boxes = [...document.querySelectorAll('[data-dl-box]')];
  if (!boxes.length) return;

  const readOptions = (select) =>
    [...select.options].map((opt) => ({
      opt,
      value: opt.value,
      kind: opt.dataset.kind || '',
      platform: opt.dataset.platform || '',
      raOs: opt.dataset.raOs || '',
      file: opt.dataset.file || '',
      tag: opt.dataset.tag || '',
    }));

  const state = boxes.map((box) => {
    const select = box.querySelector('[data-dl-select]');
    const btn = box.querySelector('[data-dl-btn]');
    const note = box.querySelector('[data-dl-note]');
    const ra = box.querySelector('[data-dl-ra]');
    const emulatorId = box.dataset.emulator || '';
    const releaseUrl = box.dataset.releaseUrl || '';
    const entry = {box, select, btn, note, ra, emulatorId, releaseUrl, touched: false, detected: null};

    const sync = (autoMatched) => {
      const opt = select.options[select.selectedIndex];
      if (!opt) return;
      const safe = safeReleaseUrl(opt.value);
      btn.setAttribute('href', safe || releaseUrl);

      const kind = opt.dataset.kind || '';
      if (note) {
        if (autoMatched && entry.detected && entry.detected.label) {
          note.textContent = `Auto-selected for ${entry.detected.label}. `;
        } else if (!entry.touched && entry.detected && entry.detected.label && !autoMatched) {
          note.textContent = `No native build for ${entry.detected.label} yet. `;
        } else if (kind === 'frontend') {
          const tag = opt.dataset.tag ? ` (${opt.dataset.tag})` : '';
          note.textContent = `All-in-one emuforge frontend${tag}. `;
        } else if (kind === 'retroarch') {
          note.textContent = 'RetroArch core zip. See installation steps below. ';
        } else if (kind === 'wasm') {
          note.textContent = 'WebAssembly core for web front ends. ';
        } else {
          note.textContent = '';
        }
      }

      if (ra) {
        if (kind === 'retroarch') {
          renderRetroArch(ra, opt, emulatorId);
        } else {
          ra.hidden = true;
          ra.replaceChildren();
        }
      }
    };

    entry.applyDetected = (detected) => {
      entry.detected = detected;
      if (entry.touched) return;
      const match = pickOption(readOptions(select), detected);
      if (match) {
        select.value = match.value;
        sync(true);
      } else {
        sync(false);
      }
    };

    select.addEventListener('change', () => {
      entry.touched = true;
      sync(false);
    });

    return entry;
  });

  const navInfo = {
    ua: navigator.userAgent || '',
    platform: navigator.platform || '',
    uadPlatform: navigator.userAgentData ? navigator.userAgentData.platform : '',
    maxTouchPoints: navigator.maxTouchPoints || 0,
  };
  const initial = detectPlatform(navInfo);
  for (const entry of state) entry.applyDetected(initial);

  // Refine CPU architecture asynchronously on Chromium browsers (e.g. Windows ARM64, Apple silicon).
  if (navigator.userAgentData && typeof navigator.userAgentData.getHighEntropyValues === 'function') {
    navigator.userAgentData.getHighEntropyValues(['architecture', 'bitness', 'platform']).then((hints) => {
      const refined = detectPlatform({
        ...navInfo,
        uadPlatform: hints.platform || navInfo.uadPlatform,
        arch: hints.architecture || '',
        bitness: hints.bitness || '',
      });
      for (const entry of state) entry.applyDetected(refined);
    }).catch(() => {});
  }
})();
