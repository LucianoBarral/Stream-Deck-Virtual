import assert from 'node:assert/strict';
import { test } from 'node:test';
import { drop, firstFree, fit, hasState, iconsOf, ink, isFree, setIcons, spill } from './grid.js';
import { icons } from './icons.js';
import { hasExit, layout, readyPages } from './pages.js';
import { presets } from './presets.js';

const item = (id, x, y, w = 1, h = 1) => ({ id, x, y, w, h });
const page = { cols: 3, rows: 2, items: [item('a', 0, 0), item('b', 1, 0), item('big', 0, 1, 2, 1)] };

test('a célula cabe na área e respeita o máximo', () => {
  assert.equal(fit(320, 210, page, 10), 100);
  assert.equal(fit(3200, 2100, page, 10, 96), 96);
});

test('acha o primeiro espaço livre ou nenhum', () => {
  assert.deepEqual(firstFree(page), { x: 2, y: 0 });
  assert.deepEqual(firstFree(page, 1, 2), { x: 2, y: 0 });
  assert.equal(firstFree(page, 2, 2), null);
});

test('mover, trocar e recusar', () => {
  const a = page.items[0];
  assert.deepEqual(drop(page, a, 2, 1), { a: { x: 2, y: 1 } });
  assert.deepEqual(drop(page, a, 1, 0), { a: { x: 1, y: 0 }, b: { x: 0, y: 0 } });
  assert.equal(drop(page, a, 0, 1), null, 'tecla de outro tamanho');
  assert.equal(drop(page, a, 3, 0), null, 'fora da grade');
  assert.deepEqual(drop(page, a, 0, 0), { a: { x: 0, y: 0 } });
});

test('a própria tecla não conta como obstáculo', () => {
  assert.ok(isFree(page, item('a', 0, 0), 'a'));
  assert.ok(!isFree(page, item('novo', 0, 0)));
});

test('a luz enfraquece com a distância e vem do lado certo', () => {
  const row = [item('a', 0, 0), item('b', 1, 0), item('c', 2, 0), item('far', 9, 0)];
  const s = spill(row, row[0]);
  assert.ok(s.b.power > s.c.power && s.b.delay < s.c.delay);
  assert.ok(s.b.x < 0, 'a luz entra pela esquerda');
  assert.equal(s.far, undefined);
  assert.equal(s.a, undefined);
});

test('o texto da tecla contrasta com a cor', () => {
  for (const dark of ['#7a5bd6', '#2a45f0', '#17181b', '#3aa878']) assert.equal(ink(dark), '#ffffff', dark);
  for (const light of ['#f4f4f5', '#f5c542']) assert.equal(ink(light), '#111214', light);
});

test('toda tecla pronta tem um ícone que existe e uma cor válida', () => {
  for (const p of presets.flatMap(([, list]) => list)) {
    assert.ok(icons[p.icon], `${p.label}: ${p.icon}`);
    assert.match(p.color, /^#[0-9a-f]{6}$/);
  }
});

test('vários ícones por tecla, sem buracos e com limite', () => {
  const i = { icon: 'play', color: '#000000' };
  assert.deepEqual(iconsOf(i), ['play']);
  setIcons(i, ['a', 'b', 'c', 'd', 'e']);
  assert.deepEqual([i.icon, i.icons], ['a', ['b', 'c', 'd']]);
  setIcons(i, []);
  assert.deepEqual([i.icon, i.icons], ['', []]);
});

test('páginas prontas cabem na grade, têm Voltar e ícones que existem', () => {
  const apps = ['Google Chrome', 'Spotify', 'Discord', 'OBS Studio (64bit)', 'Steam', 'WhatsApp'].map((name) => ({ name, target: `shell:${name}` }));
  for (const ready of readyPages)
    for (const facts of [{}, { apps, scenes: ['Jogo'], inputs: ['Mic'] }]) {
      const { items } = layout(ready, facts);
      const made = { cols: ready.cols, rows: ready.rows, items: items.map((i, id) => ({ ...i, id })) };
      for (const i of made.items) {
        assert.ok(isFree(made, i, i.id), `${ready.name}: ${i.label} fora do lugar`);
        assert.ok(icons[i.icon] && (!i.iconOn || icons[i.iconOn]), `${ready.name}: ícone ${i.icon}`);
      }
      assert.equal(items[0].kind.tap[0].do, 'back');
      assert.ok(facts.apps ? items.length > 6 : true, ready.name);
      const free = layout(ready, facts).items.length;
      const asked = ready.make({ launch: { kind: 1 }, apps: facts.apps ?? [] }).length + 1;
      assert.ok(free >= asked - 1, `${ready.name}: tecla sem espaço`);
    }
});

test('saída da página: Voltar, caminho até o início, e ciclo sem saída', () => {
  const folder = (page) => ({ kind: { type: 'folder', page } });
  const back = { kind: { type: 'button', tap: [{ do: 'back' }], hold: [] } };
  const p = { home: 'h', pages: [{ id: 'h', items: [] }, { id: 'a', items: [folder('b')] }, { id: 'b', items: [folder('a')] }, { id: 'c', items: [back] }] };
  assert.deepEqual(['h', 'a', 'b', 'c'].map((id) => hasExit(p, id)), [true, false, false, true]);
  p.pages[2].items.push(folder('h'));
  assert.ok(hasExit(p, 'a'));
});

test('ícone do momento entra no lugar do primeiro, e só reage quem tem estado', () => {
  assert.deepEqual(iconsOf({ icon: 'mic', icons: ['star'] }, 'mic-off'), ['mic-off', 'star']);
  assert.deepEqual(iconsOf({ icon: 'mic' }, undefined), ['mic']);
  const tap = (...steps) => ({ kind: { type: 'button', tap: steps, hold: [] } });
  assert.ok(hasState(tap({ do: 'mic', op: 'toggleMute' })) && hasState(tap({ do: 'media', command: 'playPause' })));
  assert.ok(!hasState(tap({ do: 'mic', op: 'up' })) && !hasState(tap({ do: 'hotkey', keys: 'Ctrl+C' })) && !hasState({ kind: { type: 'folder' } }));
  for (const n of ['volume', 'volume-1', 'volume-2', 'volume-x', 'mic', 'mic-off', 'play', 'pause', 'circle-play', 'circle-pause', 'sun', 'sun-dim', 'lock', 'lock-open', 'circle-dot', 'circle-stop', 'radio-tower', 'eye', 'eye-off', 'video', 'video-off'])
    assert.ok(icons[n], n);
});
