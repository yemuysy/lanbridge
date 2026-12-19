'use strict';
// The native settings window never loads the session controller.
(() => {
const $ = (id) => document.getElementById(id);
const invoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args);
const macSettings = /Mac/.test(navigator.platform);
const separate = document.body.classList.contains('preferences');
let settings;
if (separate) readPreferences(true);

function applyPreferences(relabel = true) {
  document.documentElement.lang = zh() ? 'zh-CN' : 'en';
  settings?.translate();
  if (separate) document.title = t('settingsTitle');
  else if (relabel) updateLabels();
  if (macSettings) {
    invoke('settings_language', { zh: zh() }).catch(() => {
      if (!separate) $('openSettings').hidden = false;
    });
  }
}
window.addEventListener('storage', (event) => {
  if (['lang', 'remember', null].includes(event.key)) {
    readPreferences(true);
    applyPreferences(event.key !== 'remember');
  }
});
window.addEventListener('languagechange', () => {
  if (lang === 'auto') applyPreferences();
});

function createSettings() {
  const labels = [];
  function add(parent, tag, key, className) {
    const node = document.createElement(tag);
    if (className) node.className = className;
    if (key) labels.push([node, key]);
    parent.append(node);
    return node;
  }
  const panel = add(document.body, separate ? 'main' : 'dialog', '', 'settings');
  panel.setAttribute('aria-labelledby', 'settingsTitle');
  panel.id = 'settings';
  add(panel, 'h1', 'settingsTitle').id = 'settingsTitle';
  add(panel, 'h2', 'general');
  const general = add(panel, 'div', '', 'row');
  add(general, 'label', 'language').htmlFor = 'settingsLang';
  const language = add(general, 'select');
  language.autofocus = true;
  language.id = 'settingsLang';
  for (const value of ['auto', 'zh', 'en']) {
    add(language, 'option', value).value = value;
  }
  language.onchange = () => {
    savePreference('lang', language.value);
    applyPreferences();
  };
  const privacy = add(panel, 'div', '', 'row');
  add(privacy, 'label', 'remember').htmlFor = 'remember';
  const history = add(privacy, 'input');
  history.type = 'checkbox';
  history.id = 'remember';
  history.setAttribute('aria-describedby', 'privacyNote');
  add(panel, 'p', 'recordHint').id = 'privacyNote';
  history.onchange = () => {
    savePreference('remember', history.checked);
    translate();
  };
  const saveError = add(panel, 'p', '', 'danger');
  saveError.id = 'prefsError';
  saveError.setAttribute('role', 'alert');
  add(panel, 'h2', 'updates');
  const current = add(panel, 'div', '', 'row');
  add(current, 'span', 'current');
  const version = add(current, 'strong');
  version.id = 'currentVersion';
  const status = add(panel, 'p', '', 'updateStatus');
  status.setAttribute('role', 'status');
  const actions = add(panel, 'div', '', 'tools');
  const check = add(actions, 'button', 'check', 'plain');
  const download = add(actions, 'button', 'download', 'primary');
  const restore = add(actions, 'button', 'rollback', 'plain');
  add(panel, 'p', 'onRequest', 'meta');
  const url = add(panel, 'code');
  const close = add(panel, 'button', 'close', 'primary closeSettings');
  close.id = 'closeSettings';
  const dismiss = () => {
    if (!separate) return panel.close();
    invoke('dismiss_settings').catch(() => {
      closeError = true;
      translate();
    });
  };
  close.onclick = dismiss;
  if (separate) {
    document.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && !e.isComposing && !e.defaultPrevented) dismiss();
    });
  }

  let meta, release, state = '', closeError = false, launching = false;
  function translate() {
    for (const [node, key] of labels) node.textContent = t(key);
    language.value = lang;
    history.checked = remember;
    saveError.textContent = t(prefsError);
    version.textContent = meta?.version || '…';
    url.textContent = meta ? 'https://github.com/' + meta.repo + '/releases' : '';
    let message = t(state);
    if (release && ['latest', 'upToDate'].includes(state)) {
      message += '   ' + release.latest;
      if (meta.windows && release.bytes) {
        message += ' · ' + (release.bytes / 1048576).toFixed(1) + ' MiB';
      }
      if (release.notes) message += '\n' + release.notes;
    }
    status.textContent = closeError ? t('failed') : message;
    status.classList.toggle('danger', closeError || state === 'updateError');
    check.disabled = launching || state === 'checkingRelease';
    download.disabled = launching;
    download.hidden = !(release?.newer && meta?.windows && release.bytes && state === 'latest');
    check.hidden = state === 'started' || !download.hidden;
    restore.hidden = !meta?.windows || state === 'started';
    restore.disabled = check.disabled;
  }
  async function load(checkOnline) {
    if (checkOnline) state = 'checkingRelease';
    translate();
    try {
      if (!meta) meta = await invoke('release_info', { check: false });
      if (checkOnline) {
        release = await invoke('release_info', { check: true });
        state = release.newer ? 'latest' : 'upToDate';
      }
    } catch {
      state = 'updateError';
    }
    translate();
  }
  async function run(rollback) {
    if (!confirm(t('confirmUpdate') + '\n\n' + t('portable'))) return;
    launching = true;
    translate();
    try {
      await invoke('release_task', {
        rollback, zh: zh(), version: rollback ? '' : release.latest,
      });
      state = 'started';
    } catch {
      state = 'updateError';
    } finally {
      launching = false;
      translate();
    }
  }
  check.onclick = () => load(true);
  download.onclick = () => run(false);
  restore.onclick = () => run(true);
  void load(false);
  return {
    translate,
    open() {
      if (!separate && !panel.open) {
        if (state === 'started') {
          state = '';
          translate();
        }
        if (prefsError === 'prefsRead') {
          readPreferences(true);
          applyPreferences();
        }
        translate();
        panel.onclose = restoreControl();
        panel.showModal();
      }
      language.focus();
    },
  };
}

if (separate) {
  settings = createSettings();
  settings.open();
} else {
  const entry = $('openSettings');
  entry.hidden = macSettings;
  entry.dataset.shortcut = macSettings ? '⌘,' : 'Ctrl+,';
  if (macSettings) entry.setAttribute('aria-keyshortcuts', 'Meta+,');
  window.showLocalSettings = () => {
    if ($('confirm').open) return;
    settings ??= createSettings();
    settings.open();
  };
  entry.onclick = window.showLocalSettings;
  document.addEventListener('keydown', (e) => {
    if (e.defaultPrevented || e.isComposing || e.altKey || e.shiftKey || $('confirm').open) return;
    if ((e.key === ',' || e.code === 'Comma') && (macSettings ? e.metaKey && !entry.hidden : e.ctrlKey)) {
      e.preventDefault();
      window.showLocalSettings();
    }
  });
}
applyPreferences(false);
})();
