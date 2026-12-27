import { invoke } from '@tauri-apps/api/core';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';

const win = getCurrentWebviewWindow();

export const api = {
  state: () => invoke('get_state'),
  save: (config) => invoke('save_config', { config }),
  press: (id, hold = false) => invoke('press', { id, hold }),
  setLevel: (id, value) => invoke('set_level', { id, value }),
  pickTarget: (sound = false) => invoke('pick_target', { sound }),
  installedApps: () => invoke('installed_apps'),
  soundDevices: () => invoke('sound_devices'),
  exportProfile: (id) => invoke('export_profile', { id }),
  previewImport: () => invoke('preview_import'),
  confirmImport: () => invoke('confirm_import'),
  fitDeck: (width, height) => invoke('fit_deck', { width, height }),
  showDeck: () => invoke('show_deck'),
  hideDeck: () => invoke('hide_deck'),
  openEditor: () => invoke('open_editor'),
  devices: () => invoke('list_devices'),
  invite: () => invoke('invite_device'),
  cancelInvite: () => invoke('cancel_invite'),
  watch: (page) => invoke('watch', { page }),
  obs: () => invoke('obs_info'),
  setObs: (enabled, port, password) => invoke('set_obs', { enabled, port, password }),
  programs: () => invoke('programs'),
  revoke: (id) => invoke('revoke_device', { id }),
  updateInfo: () => invoke('update_info'),
  checkUpdate: () => invoke('check_update'),
  installUpdate: () => invoke('install_update'),
  on: (name, fn) => win.listen(name, (e) => fn(e.payload)),
  minimize: () => win.minimize(),
  toggleMaximize: () => win.toggleMaximize(),
  close: () => win.close(),
};

const images = new Map();
/** Cada imagem é lida do disco uma vez por janela. */
export function imageUrl(hash) {
  if (!images.has(hash)) images.set(hash, invoke('get_image', { hash }));
  return images.get(hash);
}

let cover = {};
/** Capas mudam a cada música: só a última fica na memória. */
export function coverUrl(hash) {
  if (cover.hash !== hash) cover = { hash, url: invoke('get_image', { hash }) };
  return cover.url;
}

/** Junta o estado das teclas que chegou. `full` marca o começo de uma página. */
export function mergeLive(live, { items, full }) {
  for (const s of Object.values(items)) if (s.run) s.ends = Date.now() + (s.up ? -s.left : s.left); // No cronômetro, é o começo.
  return full ? items : { ...live, ...items };
}

/** Guarda o ícone de um programa, como o Explorer mostra, e devolve o hash. */
export async function storeAppIcon(target) {
  const [size, data] = await invoke('app_icon', { target });
  const canvas = Object.assign(document.createElement('canvas'), { width: size, height: size });
  const pixels = Uint8ClampedArray.from(atob(data), (c) => c.charCodeAt(0));
  canvas.getContext('2d').putImageData(new ImageData(pixels, size), 0, 0);
  return keep(canvas);
}
const keep = (canvas) => invoke('store_image', { data: canvas.toDataURL('image/webp', 0.9).split(',')[1] });

/** Reduz para 192 px antes de guardar e devolve o hash. */
export async function storeImage(file) {
  const bitmap = await createImageBitmap(file);
  const size = 192;
  const scale = Math.max(size / bitmap.width, size / bitmap.height);
  const [w, h] = [bitmap.width * scale, bitmap.height * scale];
  const canvas = Object.assign(document.createElement('canvas'), { width: size, height: size });
  canvas.getContext('2d').drawImage(bitmap, (size - w) / 2, (size - h) / 2, w, h);
  bitmap.close();
  return keep(canvas);
}

/** Junta chamadas no mesmo quadro e nunca deixa mais de uma em andamento. */
export function latestOnly(send) {
  let next, busy = false;
  return async function push(...args) {
    next = args;
    if (busy) return;
    busy = true;
    while (next) {
      const now = next;
      next = undefined;
      try { await send(...now); } catch (e) { console.error(e); }
    }
    busy = false;
  };
}
