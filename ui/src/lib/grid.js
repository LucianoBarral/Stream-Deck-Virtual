/** Tamanho da célula para a página caber na área, sem passar de `max`. */
export function fit(width, height, { cols, rows }, gap, max = Infinity) {
  const cell = Math.min((width - gap * (cols - 1)) / cols, (height - gap * (rows - 1)) / rows, max);
  return Math.max(24, Math.floor(cell));
}

export const span = (n, cell, gap) => n * cell + (n - 1) * gap;

const hits = (a, b) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;

export function inside({ x, y, w, h }, { cols, rows }) {
  return x >= 0 && y >= 0 && w >= 1 && h >= 1 && x + w <= cols && y + h <= rows;
}

export const under = (page, rect, ignore) => page.items.filter((i) => i.id !== ignore && hits(i, rect));

export const isFree = (page, rect, ignore) => inside(rect, page) && under(page, rect, ignore).length === 0;

export function firstFree(page, w = 1, h = 1) {
  for (let y = 0; y + h <= page.rows; y++)
    for (let x = 0; x + w <= page.cols; x++) if (isFree(page, { x, y, w, h })) return { x, y };
  return null;
}

/**
 * Resultado de soltar `item` em (x, y): move se há espaço, troca de lugar com uma tecla do mesmo tamanho,
 * ou `null` se não cabe.
 */
export function drop(page, item, x, y) {
  const rect = { x, y, w: item.w, h: item.h };
  if (!inside(rect, page)) return null;
  const others = under(page, rect, item.id);
  if (others.length === 0) return { [item.id]: { x, y } };
  const [o] = others;
  const swap = others.length === 1 && o.w === item.w && o.h === item.h && o.x === x && o.y === y;
  return swap ? { [item.id]: { x, y }, [o.id]: { x: item.x, y: item.y } } : null;
}

/** Luz que chega em cada tecla vizinha: força, atraso em ms e direção de onde ela vem. */
export function spill(items, source) {
  const center = (i) => [i.x + i.w / 2, i.y + i.h / 2];
  const [sx, sy] = center(source);
  const out = {};
  for (const i of items) {
    if (i.id === source.id) continue;
    const [x, y] = center(i);
    const dist = Math.hypot(x - sx, y - sy);
    const power = Math.max(0, 1 - (dist - 0.6) / 2.2);
    if (power <= 0) continue;
    const at = (d, size) => Math.round(50 + (100 * d) / size);
    out[i.id] = { power: +Math.min(1, power).toFixed(2), delay: Math.round(dist * 26), x: at(sx - x, i.w), y: at(sy - y, i.h) };
  }
  return out;
}

export const MAX_ICONS = 4;

/** Todos os ícones da tecla, em ordem. O primeiro fica em `icon` e os outros em `icons`. `now` toma o lugar do primeiro. */
export const iconsOf = (item, now) => [now || item.icon, ...(item.icons ?? [])].filter(Boolean);
export function setIcons(item, list) {
  [item.icon = '', ...item.icons] = list.slice(0, MAX_ICONS);
}

/** A tecla tem um estado que o PC conhece, então o ícone pode mudar com ele. */
export function hasState({ kind }) {
  if (kind.type === 'slider' || kind.type === 'knob') return kind.target !== 'brightness';
  if (kind.type !== 'button') return false;
  return !!kind.alt?.length || kind.tap.some((s) =>
    (['volume', 'mic'].includes(s.do) && s.op === 'toggleMute') || (s.do === 'media' && s.command === 'playPause') || (s.do === 'device' && !!s.id) ||
    s.do === 'lockProfile' || (s.do === 'obs' && !['saveReplay', 'transition'].includes(s.op)));
}

export const newId = () => crypto.randomUUID().slice(0, 13);

/** Preto ou branco, o que se lê melhor sobre a cor. A mesma conta existe em Model.kt. */
export function ink(color) {
  const [r, g, b] = [1, 3, 5].map((i) => (parseInt(color.slice(i, i + 2), 16) / 255) ** 2.2);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.42 ? '#111214' : '#ffffff';
}
