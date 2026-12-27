/** Conversa entre o formato de `Level` do núcleo e o valor de uma lista de opções. */

const names = { masterVolume: 'Volume do Windows', mic: 'Microfone', brightness: 'Brilho do monitor' };
const OBS = 'obs:';

export const levelValue = (t) => (typeof t === 'string' ? t : t.obs !== undefined ? OBS + t.obs : t.app);
export const levelTarget = (v) => (names[v] ? v : v.startsWith(OBS) ? { obs: v.slice(OBS.length) } : { app: v });
export const levelName = (t) =>
  names[t] ?? (t.obs !== undefined ? (t.obs ? `OBS: ${t.obs}` : 'Fonte do OBS (escolha)') : t.app.replace(/\.exe$/, ''));
