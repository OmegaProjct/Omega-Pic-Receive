import './style.css';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { open as openFolderDialog } from '@tauri-apps/plugin-dialog';
import { openUrl } from '@tauri-apps/plugin-opener';

interface HotkeyConfig {
  ctrl: boolean;
  alt: boolean;
  shift: boolean;
  win: boolean;
  keyCode: number;
  display: string;
}

interface AppConfig {
  setupCompleted: boolean;
  saveDir: string;
  hotkey: HotkeyConfig;
  watchWindowSecs: number;
  notificationsEnabled: boolean;
  autostartEnabled: boolean;
  listeningPaused: boolean;
  autoCheckUpdates: boolean;
}

interface SavedShotInfo {
  fileName: string;
  fullPath: string;
  savedAt: string;
}

type UpdateStatus =
  | 'idle'
  | 'checking'
  | 'up-to-date'
  | 'available'
  | 'not-published'
  | 'downloading'
  | 'downloaded'
  | 'error';

interface UpdateInfo {
  status: UpdateStatus;
  currentVersion: string;
  latestVersion?: string | null;
  releaseName?: string | null;
  releaseNotes?: string | null;
  releaseUrl: string;
  downloadUrl?: string | null;
  expectedSha256?: string | null;
  computedSha256?: string | null;
  checksumVerified: boolean;
  downloadPercent: number;
  downloadedBytes: number;
  totalBytes: number;
  error?: string | null;
}

interface AppStateSnapshot {
  config: AppConfig;
  defaultSaveDir: string;
  configError?: string | null;
  watchingActive: boolean;
  watchingRemainingSecs: number;
  recordingHotkey: boolean;
  lastSaved?: SavedShotInfo | null;
  lastError?: string | null;
  hookError?: string | null;
  savedCount: number;
  updateInfo: UpdateInfo;
}

let appState: AppStateSnapshot | null = null;
let setupDraftDir = '';
let setupDraftAutostart = false;
let feedbackBanner: { ok: boolean; text: string } | null = null;
let busyAction = false;
let activeTab: 'settings' | 'updates' = 'settings';
let recordingStartHotkeyDisplay: string | null = null;

function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className?: string,
  text?: string
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

function setBanner(ok: boolean, text: string): void {
  feedbackBanner = { ok, text };
  render();
}

function formatBytes(bytes: number): string {
  if (bytes <= 0) return '0 MB';
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

async function pickFolder(currentPath: string): Promise<string | null> {
  const selected = await openFolderDialog({
    directory: true,
    multiple: false,
    defaultPath: currentPath || undefined,
    title: 'Zielordner für Screenshots wählen',
  });
  return typeof selected === 'string' ? selected : null;
}

const CODE_TO_VK: Record<string, number> = {
  PrintScreen: 0x2c,
  Backspace: 0x08,
  Tab: 0x09,
  Enter: 0x0d,
  NumpadEnter: 0x0d,
  Pause: 0x13,
  CapsLock: 0x14,
  Space: 0x20,
  PageUp: 0x21,
  PageDown: 0x22,
  End: 0x23,
  Home: 0x24,
  ArrowLeft: 0x25,
  ArrowUp: 0x26,
  ArrowRight: 0x27,
  ArrowDown: 0x28,
  Insert: 0x2d,
  Delete: 0x2e,
  ScrollLock: 0x91,
  Semicolon: 0xba,
  Equal: 0xbb,
  Comma: 0xbc,
  Minus: 0xbd,
  Period: 0xbe,
  Slash: 0xbf,
  Backquote: 0xdc,
};

function keyboardEventToVk(e: KeyboardEvent): number | null {
  const code = e.code;
  if (CODE_TO_VK[code]) return CODE_TO_VK[code];
  if (code.startsWith('Key') && code.length === 4) return code.charCodeAt(3);
  if (code.startsWith('Digit') && code.length === 6) return code.charCodeAt(5);
  if (code.startsWith('Numpad') && code.length === 7 && code[6] >= '0' && code[6] <= '9') {
    return 0x60 + Number(code[6]);
  }
  const fMatch = /^F([1-9]|1[0-9]|2[0-4])$/.exec(code);
  if (fMatch) return 0x70 + Number(fMatch[1]) - 1;
  if (e.keyCode && e.keyCode > 0) return e.keyCode;
  return null;
}

function isPureModifierEvent(e: KeyboardEvent): boolean {
  return (
    e.key === 'Control' ||
    e.key === 'Shift' ||
    e.key === 'Alt' ||
    e.key === 'Meta' ||
    e.key === 'AltGraph'
  );
}

function syncRecordingFeedback(prev: AppStateSnapshot | null, next: AppStateSnapshot): void {
  if (prev?.recordingHotkey && !next.recordingHotkey) {
    const before = recordingStartHotkeyDisplay ?? prev.config.hotkey.display;
    recordingStartHotkeyDisplay = null;
    if (next.lastError) {
      feedbackBanner = { ok: false, text: next.lastError };
    } else if (next.config.hotkey.display !== before) {
      feedbackBanner = {
        ok: true,
        text: `Neuer Auslöser gespeichert: ${next.config.hotkey.display}`,
      };
    } else {
      feedbackBanner = { ok: true, text: 'Tastenaufnahme abgebrochen.' };
    }
  } else if (!prev?.recordingHotkey && next.recordingHotkey) {
    recordingStartHotkeyDisplay = next.config.hotkey.display;
  }
}

async function saveSettingsPatch(patch: Partial<AppConfig>): Promise<void> {
  if (!appState) return;
  const cfg = { ...appState.config, ...patch };
  try {
    busyAction = true;
    render();
    appState = await invoke<AppStateSnapshot>('update_settings', {
      saveDir: cfg.saveDir,
      watchWindowSecs: cfg.watchWindowSecs,
      notificationsEnabled: cfg.notificationsEnabled,
      autostartEnabled: cfg.autostartEnabled,
      autoCheckUpdates: cfg.autoCheckUpdates,
    });
    setBanner(true, 'Einstellungen gespeichert.');
  } catch (err) {
    setBanner(false, String(err));
  } finally {
    busyAction = false;
    render();
  }
}

function renderCorruptBanner(parent: HTMLElement, errorText: string): void {
  const alert = el('div', 'alert');
  alert.appendChild(el('strong', undefined, 'Konfigurationsdatei beschädigt'));
  alert.appendChild(el('span', undefined, errorText));
  const btn = el('button', 'btn btn-danger', 'Auf Standardwerte zurücksetzen');
  btn.type = 'button';
  btn.onclick = async () => {
    try {
      appState = await invoke<AppStateSnapshot>('reset_corrupt_config');
      setupDraftDir = appState.config.saveDir;
      setupDraftAutostart = appState.config.autostartEnabled;
      setBanner(true, 'Konfiguration sauber zurückgesetzt.');
    } catch (e) {
      setBanner(false, String(e));
    }
  };
  alert.appendChild(btn);
  parent.appendChild(alert);
}

function renderSetupView(root: HTMLElement, state: AppStateSnapshot): void {
  if (!setupDraftDir) {
    setupDraftDir = state.config.saveDir || state.defaultSaveDir;
    setupDraftAutostart = state.config.autostartEnabled;
  }

  const hero = el('section', 'setup-hero');
  const logo = el('img', 'setup-logo');
  logo.src = '/logo.png';
  logo.alt = 'Omega Pic Receive Logo';
  hero.appendChild(logo);
  hero.appendChild(el('h1', 'brand-title', 'Willkommen bei Omega Pic Receive'));
  hero.appendChild(
    el(
      'p',
      'brand-sub',
      'Wähle einmalig deinen Zielordner – danach läuft alles unauffällig neben der Uhr.'
    )
  );
  root.appendChild(hero);

  if (state.configError) {
    renderCorruptBanner(root, state.configError);
  }
  if (feedbackBanner) {
    root.appendChild(
      el('div', feedbackBanner.ok ? 'alert is-ok' : 'alert', feedbackBanner.text)
    );
  }

  const folderCard = el('section', 'card');
  const head = el('div', 'card-header');
  head.appendChild(el('h2', 'card-title', '1. Speicherort festlegen'));
  folderCard.appendChild(head);
  folderCard.appendChild(
    el(
      'p',
      'meta-line',
      'Jeder neue Screenshot wird nach dem Auslösen automatisch als verlustfreies Bild in diesem Ordner gesichert.'
    )
  );
  folderCard.appendChild(el('div', 'path-box', setupDraftDir));

  const folderActions = el('div', 'row');
  const pickBtn = el('button', 'btn', 'Anderen Ordner wählen');
  pickBtn.type = 'button';
  pickBtn.onclick = async () => {
    const chosen = await pickFolder(setupDraftDir);
    if (chosen) {
      setupDraftDir = chosen;
      render();
    }
  };
  const resetBtn = el('button', 'btn', 'Standard-Ordner');
  resetBtn.type = 'button';
  resetBtn.onclick = () => {
    setupDraftDir = state.defaultSaveDir;
    render();
  };
  folderActions.append(pickBtn, resetBtn);
  folderCard.appendChild(folderActions);
  root.appendChild(folderCard);

  const infoCard = el('section', 'card');
  infoCard.appendChild(el('h2', 'card-title', '2. So funktioniert es'));
  const steps = el('ul', 'setup-steps');

  const items: [string, string][] = [
    [
      '1',
      `Du drückst ${state.config.hotkey.display} und machst wie gewohnt deinen Screenshot.`,
    ],
    [
      '2',
      `Das Programm lauscht ${state.config.watchWindowSecs} Sekunden lang auf das neue Bild in der Zwischenablage.`,
    ],
    [
      '3',
      'Das Bild wird direkt im Ordner gespeichert und über eine kurze Meldung bestätigt.',
    ],
  ];
  for (const [num, desc] of items) {
    const li = el('li');
    li.appendChild(el('span', 'step-badge', num));
    li.appendChild(el('span', undefined, desc));
    steps.appendChild(li);
  }
  infoCard.appendChild(steps);

  const autoRow = el('label', 'toggle-row');
  const autoText = el('div', 'toggle-text');
  autoText.appendChild(el('strong', undefined, 'Automatisch mit Windows starten'));
  autoText.appendChild(
    el('span', undefined, 'Optional: Startet beim Anmelden direkt minimiert neben der Uhr.')
  );
  const autoCheck = el('input', 'toggle-input');
  autoCheck.type = 'checkbox';
  autoCheck.checked = setupDraftAutostart;
  autoCheck.onchange = () => {
    setupDraftAutostart = autoCheck.checked;
  };
  autoRow.append(autoText, autoCheck);
  infoCard.appendChild(autoRow);

  const finishBtn = el('button', 'btn btn-primary btn-block', 'Einrichtung abschließen & starten');
  finishBtn.type = 'button';
  finishBtn.disabled = busyAction;
  finishBtn.onclick = async () => {
    try {
      busyAction = true;
      feedbackBanner = null;
      render();
      appState = await invoke<AppStateSnapshot>('complete_setup', {
        saveDir: setupDraftDir,
        autostartEnabled: setupDraftAutostart,
      });
    } catch (err) {
      setBanner(false, String(err));
    } finally {
      busyAction = false;
      render();
    }
  };
  infoCard.appendChild(finishBtn);
  root.appendChild(infoCard);
}

function renderMainView(root: HTMLElement, state: AppStateSnapshot): void {
  const header = el('header', 'header-bar');
  const brand = el('div', 'brand');
  const logo = el('img', 'brand-logo');
  logo.src = '/logo.png';
  logo.alt = 'Omega Pic Receive';
  brand.appendChild(logo);
  const brandCopy = el('div');
  brandCopy.appendChild(el('h1', 'brand-title', 'Omega Pic Receive'));
  brandCopy.appendChild(
    el('p', 'brand-sub', `Version ${state.updateInfo.currentVersion} · Open Source`)
  );
  brand.appendChild(brandCopy);
  header.appendChild(brand);

  const pillClass = state.config.listeningPaused
    ? 'status-pill is-paused'
    : state.watchingActive
      ? 'status-pill is-watching'
      : 'status-pill';
  const pillLabel = state.config.listeningPaused
    ? 'Pausiert'
    : state.watchingActive
      ? `Lauscht (${state.watchingRemainingSecs}s)`
      : 'Bereit neben der Uhr';
  const pill = el('div', pillClass);
  pill.appendChild(el('span', 'status-dot'));
  pill.appendChild(el('span', undefined, pillLabel));
  header.appendChild(pill);
  root.appendChild(header);

  if (state.configError) {
    renderCorruptBanner(root, state.configError);
  }
  if (state.hookError) {
    root.appendChild(el('div', 'alert', state.hookError));
  }
  if (state.lastError) {
    root.appendChild(el('div', 'alert', state.lastError));
  }
  if (feedbackBanner) {
    root.appendChild(
      el('div', feedbackBanner.ok ? 'alert is-ok' : 'alert', feedbackBanner.text)
    );
  }

  // Tab bar
  const tabBar = el('nav', 'tab-bar');
  tabBar.setAttribute('aria-label', 'Bereiche');
  const settingsTab = el(
    'button',
    activeTab === 'settings' ? 'tab-btn is-active' : 'tab-btn',
    'Einstellungen & Status'
  );
  settingsTab.type = 'button';
  settingsTab.onclick = () => {
    activeTab = 'settings';
    render();
  };

  const upd = state.updateInfo;
  const hasUpdateBadge = upd.status === 'available' || upd.status === 'downloaded';
  const updatesTab = el(
    'button',
    activeTab === 'updates' ? 'tab-btn is-active' : 'tab-btn'
  );
  updatesTab.type = 'button';
  updatesTab.appendChild(el('span', undefined, 'Updates & Info'));
  if (hasUpdateBadge) {
    updatesTab.appendChild(el('span', 'tab-badge'));
  }
  updatesTab.onclick = () => {
    activeTab = 'updates';
    render();
  };
  tabBar.append(settingsTab, updatesTab);
  root.appendChild(tabBar);

  if (activeTab === 'settings') {
    // Status & Last Saved Card
    const statusCard = el('section', 'card');
    const statusHead = el('div', 'card-header');
    statusHead.appendChild(el('h2', 'card-title', 'Status & Letzte Aufnahme'));
    statusHead.appendChild(
      el('span', 'meta-line', `${state.savedCount} gespeichert`)
    );
    statusCard.appendChild(statusHead);

    const shotBox = el('div', 'shot-box');
    if (state.lastSaved) {
      shotBox.appendChild(el('span', 'shot-name', state.lastSaved.fileName));
      shotBox.appendChild(
        el('span', 'meta-line', `Gespeichert um ${state.lastSaved.savedAt}`)
      );
    } else {
      shotBox.appendChild(
        el(
          'span',
          'meta-line',
          `Noch kein Screenshot in dieser Sitzung. Drücke ${state.config.hotkey.display} zum Auslösen.`
        )
      );
    }
    statusCard.appendChild(shotBox);

    const quickRow = el('div', 'row');
    const pauseBtn = el(
      'button',
      'btn',
      state.config.listeningPaused ? 'Überwachung fortsetzen' : 'Überwachung pausieren'
    );
    pauseBtn.type = 'button';
    pauseBtn.onclick = async () => {
      try {
        appState = await invoke<AppStateSnapshot>('toggle_pause');
        render();
      } catch (e) {
        setBanner(false, String(e));
      }
    };
    const openDirBtn = el('button', 'btn btn-primary', 'Zielordner öffnen');
    openDirBtn.type = 'button';
    openDirBtn.onclick = async () => {
      try {
        await invoke('open_save_folder');
      } catch (e) {
        setBanner(false, String(e));
      }
    };
    quickRow.append(pauseBtn, openDirBtn);
    statusCard.appendChild(quickRow);
    root.appendChild(statusCard);

    // Trigger & Timing Card
    const keyCard = el('section', 'card');
    const keyHead = el('div', 'card-header');
    keyHead.appendChild(el('h2', 'card-title', 'Auslöser & Zeitfenster'));
    const badge = el(
      'span',
      state.recordingHotkey ? 'key-badge is-recording' : 'key-badge',
      state.recordingHotkey
        ? 'Drücke Taste/Kombi (Esc = Abbruch)...'
        : state.config.hotkey.display
    );
    keyHead.appendChild(badge);
    keyCard.appendChild(keyHead);

    const keyBtns = el('div', 'row');
    if (state.recordingHotkey) {
      const cancelBtn = el('button', 'btn btn-danger', 'Aufnahme abbrechen (Esc)');
      cancelBtn.type = 'button';
      cancelBtn.onclick = async () => {
        const prev = appState;
        const next = await invoke<AppStateSnapshot>('cancel_hotkey_recording');
        appState = next;
        syncRecordingFeedback(prev, next);
        render();
      };
      keyBtns.appendChild(cancelBtn);
    } else {
      const recBtn = el('button', 'btn', 'Neue Taste festlegen');
      recBtn.type = 'button';
      recBtn.onclick = async () => {
        feedbackBanner = null;
        recordingStartHotkeyDisplay = state.config.hotkey.display;
        appState = await invoke<AppStateSnapshot>('start_hotkey_recording');
        render();
      };
      const defKeyBtn = el('button', 'btn', 'Zurück auf Druck-Taste');
      defKeyBtn.type = 'button';
      defKeyBtn.onclick = async () => {
        try {
          appState = await invoke<AppStateSnapshot>('reset_default_hotkey');
          setBanner(true, 'Auslöser auf Druck-Taste zurückgesetzt.');
        } catch (e) {
          setBanner(false, String(e));
        }
      };
      keyBtns.append(recBtn, defKeyBtn);
    }
    keyCard.appendChild(keyBtns);

    if (state.recordingHotkey) {
      keyCard.appendChild(
        el(
          'p',
          'meta-line',
          'Drücke jetzt die gewünschte Taste oder Tastenkombination. Mit Escape (Esc) brichst du die Aufnahme ab.'
        )
      );
    }

    const rangeWrap = el('div', 'range-wrap');
    const rangeTop = el('div', 'row');
    rangeTop.appendChild(el('span', 'meta-line', 'Zeitfenster nach Tastendruck'));
    const rangeVal = el('strong', undefined, `${state.config.watchWindowSecs} Sekunden`);
    rangeTop.appendChild(rangeVal);
    rangeWrap.appendChild(rangeTop);

    const slider = el('input', 'range-input');
    slider.type = 'range';
    slider.min = '3';
    slider.max = '60';
    slider.step = '1';
    slider.value = String(state.config.watchWindowSecs);
    slider.oninput = () => {
      rangeVal.textContent = `${slider.value} Sekunden`;
    };
    slider.onchange = () => {
      void saveSettingsPatch({ watchWindowSecs: Number(slider.value) });
    };
    rangeWrap.appendChild(slider);
    keyCard.appendChild(rangeWrap);
    root.appendChild(keyCard);

    // Folder & Behavior Card
    const dirCard = el('section', 'card');
    dirCard.appendChild(el('h2', 'card-title', 'Zielordner & Verhalten'));
    dirCard.appendChild(el('div', 'path-box', state.config.saveDir));

    const dirBtns = el('div', 'row');
    const changeDirBtn = el('button', 'btn', 'Ordner ändern');
    changeDirBtn.type = 'button';
    changeDirBtn.onclick = async () => {
      const chosen = await pickFolder(state.config.saveDir);
      if (chosen) {
        await saveSettingsPatch({ saveDir: chosen });
      }
    };
    const defDirBtn = el('button', 'btn', 'Standard-Ordner');
    defDirBtn.type = 'button';
    defDirBtn.onclick = async () => {
      const def = await invoke<string>('reset_default_save_dir');
      await saveSettingsPatch({ saveDir: def });
    };
    dirBtns.append(changeDirBtn, defDirBtn);
    dirCard.appendChild(dirBtns);

    const makeToggle = (
      title: string,
      desc: string,
      checked: boolean,
      onChange: (val: boolean) => void
    ) => {
      const row = el('label', 'toggle-row');
      const txt = el('div', 'toggle-text');
      txt.appendChild(el('strong', undefined, title));
      txt.appendChild(el('span', undefined, desc));
      const input = el('input', 'toggle-input');
      input.type = 'checkbox';
      input.checked = checked;
      input.onchange = () => onChange(input.checked);
      row.append(txt, input);
      return row;
    };

    dirCard.appendChild(
      makeToggle(
        'Windows-Meldung bei Speicherung',
        'Zeigt eine kurze Benachrichtigung, sobald das Bild gesichert wurde.',
        state.config.notificationsEnabled,
        (val) => void saveSettingsPatch({ notificationsEnabled: val })
      )
    );
    dirCard.appendChild(
      makeToggle(
        'Mit Windows starten',
        'Startet beim Hochfahren unauffällig im Hintergrund neben der Uhr.',
        state.config.autostartEnabled,
        (val) => void saveSettingsPatch({ autostartEnabled: val })
      )
    );
    dirCard.appendChild(
      makeToggle(
        'Automatisch nach Updates suchen',
        'Prüft beim Programmstart kurz auf neue Versionen.',
        state.config.autoCheckUpdates,
        (val) => void saveSettingsPatch({ autoCheckUpdates: val })
      )
    );
    root.appendChild(dirCard);
    return;
  }

  // Updates & Info Tab (Omega Orbit Pattern)
  const updCard = el('section', 'card');
  const updHead = el('div', 'card-header');
  updHead.appendChild(el('h2', 'card-title', 'Programm-Updates'));
  updHead.appendChild(el('span', 'meta-line', `Installiert: v${upd.currentVersion}`));
  updCard.appendChild(updHead);

  let updStatusText = 'Bereit zur Update-Prüfung.';
  if (upd.status === 'checking') updStatusText = 'Suche nach neuer Version...';
  else if (upd.status === 'up-to-date')
    updStatusText = `Du nutzt bereits die neueste Version (v${upd.latestVersion ?? upd.currentVersion}).`;
  else if (upd.status === 'not-published')
    updStatusText = 'Noch kein öffentliches Release veröffentlicht.';
  else if (upd.status === 'available')
    updStatusText = `Neue Version v${upd.latestVersion ?? ''} verfügbar!`;
  else if (upd.status === 'downloading')
    updStatusText = `Lade Update (${upd.downloadPercent}% · ${formatBytes(upd.downloadedBytes)} / ${formatBytes(upd.totalBytes)})...`;
  else if (upd.status === 'downloaded')
    updStatusText = `Update v${upd.latestVersion ?? ''} geladen und Prüfsumme bestätigt.`;
  else if (upd.status === 'error')
    updStatusText = upd.error || 'Update-Prüfung fehlgeschlagen.';

  updCard.appendChild(
    el('p', upd.status === 'error' ? 'alert' : 'meta-line', updStatusText)
  );

  if (upd.status === 'downloading' || upd.status === 'downloaded') {
    const track = el('div', 'progress-track');
    const fill = el('div', 'progress-fill');
    fill.style.width = `${upd.downloadPercent}%`;
    track.appendChild(fill);
    updCard.appendChild(track);
  }

  if (upd.status === 'available' && upd.releaseNotes) {
    updCard.appendChild(el('div', 'release-notes', upd.releaseNotes));
  }

  const updBtns = el('div', 'row');
  if (upd.status === 'downloading') {
    const cancelDl = el('button', 'btn btn-danger', 'Download abbrechen');
    cancelDl.type = 'button';
    cancelDl.onclick = () => void invoke('cancel_update_download');
    updBtns.appendChild(cancelDl);
  } else if (upd.status === 'downloaded') {
    const installBtn = el('button', 'btn btn-primary', 'Jetzt installieren & neu starten');
    installBtn.type = 'button';
    installBtn.onclick = async () => {
      try {
        await invoke('install_update');
      } catch (e) {
        setBanner(false, String(e));
      }
    };
    updBtns.appendChild(installBtn);
  } else {
    const checkBtn = el('button', 'btn btn-primary', 'Nach Updates suchen');
    checkBtn.type = 'button';
    checkBtn.disabled = upd.status === 'checking';
    checkBtn.onclick = () => void invoke('check_for_updates');
    updBtns.appendChild(checkBtn);

    if (upd.status === 'available') {
      const dlBtn = el('button', 'btn', 'Update herunterladen');
      dlBtn.type = 'button';
      dlBtn.onclick = () => void invoke('start_update_download');
      updBtns.appendChild(dlBtn);
    }
  }

  const ghBtn = el('button', 'btn', 'Release-Seite öffnen');
  ghBtn.type = 'button';
  ghBtn.onclick = () => void openUrl(upd.releaseUrl);
  updBtns.appendChild(ghBtn);
  updCard.appendChild(updBtns);
  root.appendChild(updCard);

  const aboutCard = el('section', 'card');
  aboutCard.appendChild(el('h2', 'card-title', 'Über Omega Pic Receive'));
  aboutCard.appendChild(
    el(
      'p',
      'meta-line',
      'Quelloffenes Windows-Werkzeug von Omega Projects. Alle Updates werden vor dem Start verpflichtend per SHA-256-Prüfsumme verifiziert.'
    )
  );
  const repoBtn = el('button', 'btn', 'GitHub-Projekt öffnen');
  repoBtn.type = 'button';
  repoBtn.onclick = () => void openUrl('https://github.com/OmegaProjct/Omega-Pic-Receive');
  aboutCard.appendChild(repoBtn);
  root.appendChild(aboutCard);
}

function render(): void {
  const root = document.getElementById('app');
  if (!root || !appState) return;
  root.innerHTML = '';
  if (!appState.config.setupCompleted) {
    renderSetupView(root, appState);
  } else {
    renderMainView(root, appState);
  }
}

async function bootstrap(): Promise<void> {
  appState = await invoke<AppStateSnapshot>('get_app_state');
  render();

  window.addEventListener(
    'keydown',
    async (e) => {
      if (!appState?.recordingHotkey) return;
      e.preventDefault();
      e.stopPropagation();

      if (e.repeat || isPureModifierEvent(e)) return;

      const prev = appState;
      if (e.key === 'Escape' || e.code === 'Escape') {
        try {
          const next = await invoke<AppStateSnapshot>('cancel_hotkey_recording');
          appState = next;
          syncRecordingFeedback(prev, next);
          render();
        } catch (err) {
          setBanner(false, String(err));
        }
        return;
      }

      const keyCode = keyboardEventToVk(e);
      if (!keyCode) return;

      try {
        const next = await invoke<AppStateSnapshot>('set_hotkey', {
          ctrl: e.ctrlKey,
          alt: e.altKey,
          shift: e.shiftKey,
          win: e.metaKey,
          keyCode,
        });
        appState = next;
        syncRecordingFeedback(prev, next);
        render();
      } catch (err) {
        setBanner(false, String(err));
      }
    },
    true
  );

  await listen<AppStateSnapshot>('app-state-changed', (event) => {
    const prev = appState;
    appState = event.payload;
    syncRecordingFeedback(prev, appState);
    render();
  });

  await listen<UpdateInfo>('update-state-changed', (event) => {
    if (appState) {
      appState = { ...appState, updateInfo: event.payload };
      render();
    }
  });
}

void bootstrap();
