const $ = selector => document.querySelector(selector);
let state = null;
let menu = null;
let iconData = null;
let dragged = null;
const grid = $('#grid');
const overlay = $('#overlay');
const adminPanel = location.pathname.startsWith('/admin');

async function api(path, options = {}) {
  const response = await fetch('/api/' + path, {
    ...options,
    headers: { 'Content-Type': 'application/json', ...(options.headers || {}) },
  });
  if (!response.ok) throw Error((await response.text()) || `Fehler (${response.status})`);
  return response.status === 204 ? null : response.json();
}

function esc(value = '') {
  return String(value).replace(/[&<>"']/g, char => ({
    '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;',
  })[char]);
}

function tile(app, isAdmin = false) {
  const element = document.createElement('a');
  element.className = 'app-card' + (isAdmin ? ' is-admin' : '');
  element.href = `/go/${encodeURIComponent(app.id)}${isAdmin ? '?admin=true' : ''}`;
  element.target = '_blank';
  element.rel = 'noopener noreferrer';
  element.dataset.id = app.id;
  element.innerHTML = `<span class="icon-box${app.icon_url ? ' has-image' : ''}">${app.icon_url
    ? `<img class="app-icon" src="${app.icon_url}" alt="">`
    : `<span class="fallback-icon">${esc(app.name.slice(0, 1).toUpperCase())}</span>`
    }</span><span class="app-name">${esc(app.name)}</span>`;
  if (isAdmin) {
    element.draggable = true;
    element.addEventListener('contextmenu', event => {
      event.preventDefault();
      event.stopPropagation();
      showContext(event.clientX, event.clientY, app);
    });
    element.addEventListener('dragstart', event => {
      dragged = app.id;
      event.dataTransfer.effectAllowed = 'move';
      event.dataTransfer.setData('text/plain', app.id);
      element.classList.add('dragging');
    });
    element.addEventListener('dragend', () => {
      element.classList.remove('dragging');
      dragged = null;
    });
  }
  return element;
}

function render() {
  const isAdmin = adminPanel && state.admin;
  document.body.classList.toggle('admin-mode', isAdmin);
  document.body.classList.toggle('admin-page', isAdmin);
  $('#topbar').hidden = !isAdmin;
  $('#admin-brand').textContent = `${state.title || 'HomeHub'} - Adminpanel`;
  $('#headline').textContent = state.title || 'HomeHub';
  document.title = isAdmin ? `${state.title || 'HomeHub'} - Adminpanel` : (state.title || 'HomeHub');
  if (state.background) {
    document.body.style.background = `linear-gradient(#111819aa,#111819aa),url("${state.background}") center/cover fixed`;
  } else {
    document.body.style.background = '';
  }

  grid.replaceChildren();
  const apps = state.apps.slice().sort((a, b) => a.order - b.order);
  apps.forEach(app => grid.append(tile(app, isAdmin)));
  if (!isAdmin) return;

  const add = document.createElement('button');
  add.className = 'app-card utility-card add-card';
  add.innerHTML = '<span class="icon-box"><img class="utility-symbol" src="/icons/plus.svg" alt="" aria-hidden="true"></span><span class="app-name">Link hinzufügen</span>';
  add.onclick = () => openApp();
  grid.append(add);

  const settings = document.createElement('button');
  settings.className = 'app-card utility-card';
  settings.innerHTML = '<span class="icon-box"><img class="utility-symbol" src="/icons/settings.svg" alt="" aria-hidden="true"></span><span class="app-name">Einstellungen</span>';
  settings.onclick = openSettings;
  grid.append(settings);
}

async function load() {
  state = await api(`state${adminPanel ? '?admin=true' : ''}`);
  if (adminPanel && !state.admin) {
    openLogin(state.setup);
    return;
  }
  overlay.classList.add('hidden');
  render();
}

function openLogin(setup) {
  $('#login-title').textContent = setup ? 'HomeHub einrichten' : 'Homehub verwalten';
  $('#login-copy').textContent = setup
    ? 'Lege ein Admin-Passwort fest und gib deinem Dashboard einen Titel.'
    : 'Passworteingabe erforderlich';
  $('#setup-title-row').hidden = !setup;
  $('#login-submit').textContent = setup ? 'Einrichtung abschließen' : 'Anmelden';
  $('#password').autocomplete = setup ? 'new-password' : 'current-password';
  $('#password').minLength = setup ? 10 : 1;
  $('#login-error').textContent = '';
  overlay.classList.remove('hidden');
  setTimeout(() => $('#password').focus(), 80);
}

$('#login-form').onsubmit = async event => {
  event.preventDefault();
  const setup = state?.setup;
  try {
    await api('login', {
      method: 'POST',
      body: JSON.stringify({
        password: $('#password').value,
        remember: $('#remember').checked,
        title: setup && !$('#skip-title').checked ? ($('#setup-title').value.trim() || null) : null,
      }),
    });
    location.href = '/admin';
  } catch (error) {
    $('#login-error').textContent = error.message;
  }
};

$('#skip-title').onchange = event => {
  $('#setup-title').disabled = event.target.checked;
};

$('#logout-button').onclick = async () => {
  await api('logout', { method: 'POST' });
  location.href = '/';
};

$('#close-login').onclick = () => {
  overlay.classList.add('hidden');
  if (adminPanel) location.href = '/';
};
overlay.addEventListener('click', event => {
  if (event.target === overlay && adminPanel) location.href = '/';
});

function hideMenu() {
  menu?.remove();
  menu = null;
}
document.addEventListener('click', hideMenu);

function showContext(x, y, app) {
  hideMenu();
  menu = document.createElement('div');
  menu.className = 'context-menu';
  menu.style.left = Math.min(x, innerWidth - 165) + 'px';
  menu.style.top = Math.min(y, innerHeight - 100) + 'px';
  menu.innerHTML = '<button data-action="edit">Bearbeiten</button><button class="danger" data-action="delete">Löschen</button>';
  document.body.append(menu);
  menu.onclick = async event => {
    const action = event.target.dataset.action;
    if (action === 'edit') openApp(app);
    if (action === 'delete' && confirm(`„${app.name}“ wirklich löschen?`)) {
      await api('apps/' + app.id, { method: 'DELETE' });
      await load();
    }
    hideMenu();
  };
}

grid.addEventListener('dragover', event => {
  if (!dragged) return;
  event.preventDefault();
  const target = event.target.closest('.app-card[data-id]');
  if (!target || target.dataset.id === dragged) return;
  const bounds = target.getBoundingClientRect();
  const after = event.clientY > bounds.top + bounds.height / 2
    || (Math.abs(event.clientY - bounds.top - bounds.height / 2) < bounds.height / 3
      && event.clientX > bounds.left + bounds.width / 2);
  grid.insertBefore(grid.querySelector(`[data-id="${CSS.escape(dragged)}"]`), after ? target.nextSibling : target);
});
grid.addEventListener('drop', async event => {
  if (!dragged || !state?.admin) return;
  event.preventDefault();
  const ids = [...grid.querySelectorAll('.app-card[data-id]')].map(element => element.dataset.id);
  dragged = null;
  try {
    await api('apps/reorder', { method: 'PUT', body: JSON.stringify(ids) });
    await load();
  } catch (error) {
    console.error(error);
    await load();
  }
});

function appDialog(app) {
  let iconData = null;
  let removeIcon = false;
  const dialog = document.createElement('div');
  dialog.className = 'overlay';
  dialog.id = 'modal';
  dialog.innerHTML = `<section class="dialog modal-wide">
    <button class="close" data-close aria-label="Schließen"><img class="utility-symbol" src="/icons/close.svg" alt="" aria-hidden="true"></button>
    <h2>${app ? 'App bearbeiten' : 'Link hinzufügen'}</h2>
    <form id="app-form"><div class="form-grid">
      <div class="full"><label class="field-label" for="app-name">Name</label><input class="field" id="app-name" required maxlength="60" value="${esc(app?.name || '')}"></div>
      <div class="full"><span class="field-label">App-Icon · max. 5 MB</span><input type="file" id="icon-file" accept="image/*" hidden><div id="icon-picker"></div></div>
      <div class="full"><label class="field-label" for="app-address">IP-Adresse / URL</label><input class="field" id="app-address" required value="${esc(app?.url || app?.address || '')}"></div>
      <div class="full toggle-row"><span class="toggle-copy"><strong>Im Dashboard sichtbar</strong></span><input class="switch" id="app-public" type="checkbox" ${app?.public !== false ? 'checked' : ''}></div>
    </div><p class="error" id="app-error"></p><div class="modal-actions"><button type="button" class="secondary" data-close>Abbrechen</button><button class="primary" type="submit">Speichern</button></div></form>
  </section>`;
  document.body.append(dialog);
  dialog.querySelectorAll('[data-close]').forEach(button => button.onclick = () => dialog.remove());
  dialog.addEventListener('click', event => { if (event.target === dialog) dialog.remove(); });

  const fileInput = dialog.querySelector('#icon-file');
  const picker = dialog.querySelector('#icon-picker');
  const showIconPicker = source => {
    picker.innerHTML = source
      ? `<div class="selected-image"><img class="selected-icon" src="${source}" alt="App-Icon-Vorschau"><div class="image-actions"><button type="button" class="glass-button" data-icon-change>Bild ändern</button><button type="button" class="glass-button danger-button" data-icon-remove>Bild entfernen</button></div></div>`
      : '<div class="icon-dropzone" role="button" tabindex="0"><span>Icon hier ablegen oder anklicken</span></div>';
    picker.querySelector('[data-icon-change]')?.addEventListener('click', () => {
      fileInput.value = '';
      fileInput.click();
    });
    picker.querySelector('[data-icon-remove]')?.addEventListener('click', () => {
      iconData = null;
      removeIcon = Boolean(app?.icon_url);
      showIconPicker(null);
    });
    const zone = picker.querySelector('.icon-dropzone');
    if (zone) {
      zone.addEventListener('click', () => fileInput.click());
      zone.addEventListener('keydown', event => {
        if (event.key === 'Enter' || event.key === ' ') {
          event.preventDefault();
          fileInput.click();
        }
      });
      zone.addEventListener('dragover', event => {
        event.preventDefault();
        zone.classList.add('is-drag-over');
      });
      zone.addEventListener('dragleave', () => zone.classList.remove('is-drag-over'));
      zone.addEventListener('drop', event => {
        event.preventDefault();
        zone.classList.remove('is-drag-over');
        chooseIcon(event.dataTransfer.files[0]);
      });
    }
  };
  const chooseIcon = async file => {
    if (!file) return;
    if (file.size > 5 * 1024 * 1024) {
      dialog.querySelector('#app-error').textContent = 'Das Icon darf maximal 5 MB groß sein.';
      return;
    }
    iconData = await fileData(file);
    removeIcon = false;
    showIconPicker(iconData);
  };
  fileInput.onchange = event => chooseIcon(event.target.files[0]);
  showIconPicker(app?.icon_url || null);
  dialog.querySelector('#app-form').onsubmit = async event => {
    event.preventDefault();
    try {
      const read = selector => dialog.querySelector(selector).value.trim();
      const payload = {
        name: read('#app-name'),
        address: normalizeUrl(read('#app-address')),
        url: null,
        icon: iconData,
        remove_icon: removeIcon,
        public: dialog.querySelector('#app-public').checked,
        order: app?.order ?? state.apps.length,
      };
      await api('apps' + (app ? '/' + app.id : ''), {
        method: app ? 'PUT' : 'POST',
        body: JSON.stringify(payload),
      });
      dialog.remove();
      await load();
    } catch (error) {
      dialog.querySelector('#app-error').textContent = error.message;
    }
  };
}

function openApp(app) { appDialog(app); }
function normalizeUrl(value) {
  const url = /^[a-z][a-z0-9+.-]*:\/\//i.test(value) ? value : 'http://' + value;
  if (!/^https?:\/\//i.test(url) || /\s/.test(url)) {
    throw Error('Bitte eine gültige HTTP- oder HTTPS-Adresse eingeben.');
  }
  return url;
}
function fileData(file) {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result);
    reader.onerror = reject;
    reader.readAsDataURL(file);
  });
}

async function uploadBackground(file) {
  const chunkSize = 512 * 1024;
  let id = null;
  for (let offset = 0; offset < file.size; offset += chunkSize) {
    const data = (await fileData(file.slice(offset, offset + chunkSize))).split(',')[1];
    const result = await api('background/chunks', {
      method: 'POST',
      body: JSON.stringify({ id, data }),
    });
    id = result.id;
  }
  if (!id) throw Error('Das Hintergrundbild ist leer.');
  return `file:${id}:${file.type || 'image/png'}`;
}

function openSettings() {
  const dialog = document.createElement('div');
  dialog.className = 'overlay';
  dialog.id = 'modal';
  dialog.innerHTML = `<section class="dialog modal-wide settings-dialog">
    <button class="close" data-close aria-label="Schließen"><img class="utility-symbol" src="/icons/close.svg" alt="" aria-hidden="true"></button>
    <h2>Einstellungen</h2><p class="dialog-copy">Version ${state.version}</p>
    <form id="settings-form"><div class="form-grid">
      <div class="full"><label class="field-label" for="dashboard-title">Dashboard Name</label><input class="field" id="dashboard-title" required maxlength="80" value="${esc(state.title || 'HomeHub')}"></div>
      <div class="full"><span class="field-label">Hintergrundbild</span><div class="wallpaper-editor"><div class="wallpaper-preview" id="wallpaper-preview">${state.background ? `<img id="bg-preview" src="${state.background}" alt="Dashboard-Hintergrund Vorschau">` : '<span id="wallpaper-empty">Kein Hintergrundbild ausgewählt</span>'}</div><div class="image-actions wallpaper-actions"><input type="file" id="bg-file" accept="image/*" hidden><button type="button" class="glass-button" id="change-bg">Bild ändern</button><button type="button" class="glass-button danger-button" id="clear-bg" ${state.background ? '' : 'disabled'}>Bild entfernen</button></div></div></div>
      <div class="full section-divider"><span class="field-label">eigener DNS-Server</span></div>
      <div><label class="field-label" for="dns-primary">Primär</label><input class="field" id="dns-primary" value="${esc(state.dns_primary || '')}" placeholder="z. B. 192.168.1.2" autocomplete="off"></div>
      <div><label class="field-label" for="dns-fallback">Sekundär (Fallback)</label><input class="field" id="dns-fallback" value="${esc(state.dns_fallback || '')}" placeholder="z. B. 192.168.1.3" autocomplete="off"></div>
      <div class="full section-divider"><span class="field-label">Admin-Passwort ändern</span></div>
      <div class="full"><label class="field-label" for="current-password">Aktuelles Passwort</label><input class="field" id="current-password" type="password" autocomplete="current-password"></div>
      <div class="full"><label class="field-label" for="new-password">Neues Passwort · mindestens 10 Zeichen</label><input class="field" id="new-password" type="password" autocomplete="new-password"></div>
    </div><p class="error" id="settings-error"></p><div class="modal-actions"><button type="button" class="secondary" data-close>Abbrechen</button><button class="primary" type="submit">Speichern</button></div></form>
  </section>`;
  document.body.append(dialog);
  let background = null;
  let previewUrl = null;
  const fileInput = dialog.querySelector('#bg-file');
  const preview = dialog.querySelector('#wallpaper-preview');
  const releasePreview = () => { if (previewUrl) URL.revokeObjectURL(previewUrl); };
  const closeDialog = () => { releasePreview(); dialog.remove(); };
  dialog.querySelectorAll('[data-close]').forEach(button => button.onclick = closeDialog);
  dialog.addEventListener('click', event => { if (event.target === dialog) closeDialog(); });
  dialog.querySelector('#change-bg').onclick = () => {
    fileInput.value = '';
    fileInput.click();
  };
  fileInput.onchange = event => {
    const file = event.target.files[0];
    if (!file) return;
    releasePreview();
    background = file;
    previewUrl = URL.createObjectURL(file);
    preview.innerHTML = `<img id="bg-preview" src="${previewUrl}" alt="Dashboard-Hintergrund Vorschau">`;
    dialog.querySelector('#clear-bg').disabled = false;
  };
  dialog.querySelector('#clear-bg').onclick = () => {
    releasePreview();
    previewUrl = null;
    background = '';
    preview.innerHTML = '<span id="wallpaper-empty">Kein Hintergrundbild ausgewählt</span>';
    dialog.querySelector('#clear-bg').disabled = true;
  };
  dialog.querySelector('#settings-form').onsubmit = async event => {
    event.preventDefault();
    try {
      await api('settings', {
        method: 'PUT',
        body: JSON.stringify({
          title: dialog.querySelector('#dashboard-title').value.trim(),
          background: background instanceof File ? await uploadBackground(background) : background,
          dns_primary: dialog.querySelector('#dns-primary').value.trim(),
          dns_fallback: dialog.querySelector('#dns-fallback').value.trim(),
          current_password: dialog.querySelector('#current-password').value || null,
          new_password: dialog.querySelector('#new-password').value || null,
        }),
      });
      closeDialog();
      await load();
    } catch (error) {
      dialog.querySelector('#settings-error').textContent = error.message;
    }
  };
}

window.addEventListener('keydown', event => {
  if (event.key === 'Escape') {
    hideMenu();
    document.querySelectorAll('#modal').forEach(element => element.remove());
    if (adminPanel) overlay.classList.add('hidden');
  }
});

load().catch(error => {
  console.error(error);
  $('#headline').textContent = 'HomeHub';
});
