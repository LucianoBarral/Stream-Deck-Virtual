// Gera ui/src/tokens.css a partir de ui/tokens.json.
import { readFileSync, writeFileSync } from 'node:fs';

const root = new URL('../ui/', import.meta.url);
const tokens = JSON.parse(readFileSync(new URL('tokens.json', root), 'utf8'));

/** Resolve a mola (massa 1, amortecimento relativo < 1) e devolve a curva como `linear()`. */
function spring({ stiffness, damping }) {
  const w = Math.sqrt(stiffness);
  const wd = w * Math.sqrt(1 - damping * damping);
  const at = (t) => 1 - Math.exp(-damping * w * t) * (Math.cos(wd * t) + ((damping * w) / wd) * Math.sin(wd * t));
  const seconds = Math.log(200) / (damping * w); // até sobrar 0,5% do movimento
  const points = Array.from({ length: 25 }, (_, i) => (i === 24 ? 1 : +at((seconds * i) / 24).toFixed(3)));
  return { ms: Math.round(seconds * 1000), curve: `linear(${points.join(', ')})` };
}

const lines = [];
for (const [k, v] of Object.entries(tokens.color)) lines.push(`--${k}: ${v};`);
for (const [k, v] of Object.entries(tokens.size)) lines.push(`--${k}: ${v}px;`);
for (const [k, v] of Object.entries(tokens.spring)) {
  const { ms, curve } = spring(v);
  lines.push(`--${k}-ms: ${ms}ms;`, `--${k}: ${curve};`);
}
writeFileSync(new URL('src/tokens.css', root), `/* Gerado por scripts/tokens.mjs. Edite ui/tokens.json. */\n:root {\n  ${lines.join('\n  ')}\n}\n`);
