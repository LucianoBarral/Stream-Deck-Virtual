// Gera os recursos do app Android a partir das mesmas fontes do Windows:
// ui/tokens.json, os ícones do editor e as fontes do npm.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { inflateSync } from 'node:zlib';
import { icons } from '../ui/src/lib/icons.js';

const root = new URL('../', import.meta.url);
const main = new URL('android/app/src/main/', root);
const write = (path, data) => {
  const url = new URL(path, main);
  mkdirSync(new URL('.', url), { recursive: true });
  writeFileSync(url, data);
};

// ---- cores, medidas e molas ----

const tokens = JSON.parse(readFileSync(new URL('ui/tokens.json', root), 'utf8'));
const camel = (s) => s.replace(/(^|-)(\w)/g, (_, __, c) => c.toUpperCase());
const argb = (hex) => `Color(0xFF${hex.slice(1).toUpperCase()})`;
const kt = [
  ...Object.entries(tokens.color).map(([k, v]) => `    val ${camel(k)} = ${argb(v)}`),
  ...['gap', 'pad', 'radius'].map((k) => `    val ${camel(k)} = ${tokens.size[k]}.dp`),
  ...Object.entries(tokens.spring).map(([k, v]) => `    fun <T> spring${camel(k)}() = spring<T>(dampingRatio = ${v.damping}f, stiffness = ${v.stiffness}f)`),
];
write('java/app/streamdeckvirtual/deck/Tokens.kt', `// Gerado por scripts/android-assets.mjs. Edite ui/tokens.json.
package app.streamdeckvirtual.deck

import androidx.compose.animation.core.spring
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

object Tokens {
${kt.join('\n')}
}
`);

// ---- ícones: cada forma vira um caminho, separado por | porque um m minúsculo é relativo ao anterior ----

const shape = {
  path: (a) => a.d,
  circle: ({ cx, cy, r }) => `M${cx - r} ${cy}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0`,
  ellipse: ({ cx, cy, rx, ry }) => `M${cx - rx} ${cy}a${rx} ${ry} 0 1 0 ${2 * rx} 0a${rx} ${ry} 0 1 0 ${-2 * rx} 0`,
  line: ({ x1, y1, x2, y2 }) => `M${x1} ${y1}L${x2} ${y2}`,
  polyline: ({ points }) => `M${points.trim().replace(/\s+/g, ' L')}`,
  polygon: ({ points }) => `M${points.trim().replace(/\s+/g, ' L')}Z`,
  rect({ x = 0, y = 0, width: w, height: h, rx, ry }) {
    const r = rx ?? ry ?? 0;
    return r
      ? `M${x + r} ${y}h${w - 2 * r}a${r} ${r} 0 0 1 ${r} ${r}v${h - 2 * r}a${r} ${r} 0 0 1 ${-r} ${r}h${2 * r - w}a${r} ${r} 0 0 1 ${-r} ${-r}v${2 * r - h}a${r} ${r} 0 0 1 ${r} ${-r}Z`
      : `M${x} ${y}h${w}v${h}h${-w}Z`;
  },
};
const numeric = (attrs) => Object.fromEntries(Object.entries(attrs).map(([k, v]) => [k, k === 'd' || k === 'points' || isNaN(v) ? v : +v]));
const lines = Object.entries(icons).map(([name, nodes]) => `${name}\t${nodes.map(([tag, attrs]) => shape[tag](numeric(attrs))).join('|')}`);
write('assets/icons.txt', lines.join('\n'));

// ---- fontes: o Android não lê WOFF, então as tabelas são reempacotadas em TTF ----

function ttf(woff) {
  const count = woff.readUInt16BE(12);
  const tables = Array.from({ length: count }, (_, i) => {
    const at = 44 + i * 20;
    const [offset, packed, size] = [4, 8, 12].map((o) => woff.readUInt32BE(at + o));
    const raw = woff.subarray(offset, offset + packed);
    return { tag: woff.subarray(at, at + 4), sum: woff.subarray(at + 16, at + 20), data: packed < size ? inflateSync(raw) : raw };
  });
  const power = Math.floor(Math.log2(count));
  const head = Buffer.alloc(12 + 16 * count);
  woff.copy(head, 0, 4, 8);
  head.writeUInt16BE(count, 4);
  head.writeUInt16BE(16 << power, 6);
  head.writeUInt16BE(power, 8);
  head.writeUInt16BE(count * 16 - (16 << power), 10);
  let offset = head.length;
  const body = tables.map(({ tag, sum, data }, i) => {
    const at = 12 + i * 16;
    tag.copy(head, at);
    sum.copy(head, at + 4);
    head.writeUInt32BE(offset, at + 8);
    head.writeUInt32BE(data.length, at + 12);
    const padded = Buffer.concat([data, Buffer.alloc((4 - (data.length % 4)) % 4)]);
    offset += padded.length;
    return padded;
  });
  return Buffer.concat([head, ...body]);
}
const font = (pkg, weight) => ttf(readFileSync(new URL(`node_modules/@fontsource/${pkg}/files/${pkg}-latin-${weight}-normal.woff`, root)));
write('res/font/barlow.ttf', font('barlow', 400));
write('res/font/barlow_semi.ttf', font('barlow-semi-condensed', 600));

// ---- ícone do app: a tecla acesa entre três apagadas ----

const key = (x, y, color) => `  <path android:fillColor="${color}" android:pathData="M${x + 5} ${y}h9a5 5 0 0 1 5 5v9a5 5 0 0 1 -5 5h-9a5 5 0 0 1 -5 -5v-9a5 5 0 0 1 5 -5Z"/>`;
const { cap, signal } = { cap: tokens.color['cap-high'], signal: tokens.color.signal };
write('res/drawable/ic_deck.xml', `<vector xmlns:android="http://schemas.android.com/apk/res/android" android:width="108dp" android:height="108dp" android:viewportWidth="108" android:viewportHeight="108">
${[key(33, 33, cap), key(56, 33, signal), key(33, 56, cap), key(56, 56, cap)].join('\n')}
</vector>
`);
write('res/mipmap-anydpi/ic_launcher.xml', `<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
  <background android:drawable="@color/case_dark"/>
  <foreground android:drawable="@drawable/ic_deck"/>
</adaptive-icon>
`);
write('res/values/colors.xml', `<resources>\n  <color name="case_dark">${tokens.color.case}</color>\n</resources>\n`);
console.log(`${lines.length} ícones, 2 fontes e os tokens do Android gerados`);
