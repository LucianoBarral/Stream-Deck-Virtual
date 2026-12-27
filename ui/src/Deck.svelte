<script>
  import { onMount, tick } from 'svelte';
  import Icon from './Icon.svelte';
  import Keycap from './Keycap.svelte';
  import Strip from './Strip.svelte';
  import tokens from '../tokens.json';
  import { api, latestOnly, mergeLive } from './lib/api.js';
  import { fit, span, spill } from './lib/grid.js';
  import { hasExit } from './lib/pages.js';

  let { initial } = $props();
  const { cell: CELL, gap: GAP, pad: PAD, bar: BAR, strip: STRIP } = tokens.size;
  const calm = matchMedia('(prefers-reduced-motion: reduce)');

  // svelte-ignore state_referenced_locally
  let config = $state.raw(initial.config);
  let live = $state.raw({});
  let trail = $state.raw([]); // páginas abertas a partir do início, com a tecla de origem
  let status = $state.raw({});
  let lights = $state.raw({});
  let failure = $state(null);
  let forward = true;

  let profile = $derived(config.profiles.find((p) => p.id === config.activeProfile));
  let home = $derived(profile.pages.find((p) => p.id === profile.home));
  let page = $derived(profile.pages.find((p) => p.id === trail.at(-1)?.page) ?? home);
  let dials = $derived(profile.strip === false ? [] : profile.dials);
  // Quem volta de página são as teclas. A seta só aparece se a página não tiver nenhuma saída.
  let stuck = $derived(trail.length > 0 && !hasExit(profile, page.id));
  let area = $derived({ w: span(home.cols, CELL, GAP), h: span(home.rows, CELL, GAP) });
  let cell = $derived(fit(area.w, area.h, page, GAP));

  $effect(() => {
    api.fitDeck(area.w + PAD * 2, area.h + PAD * 2 + BAR + (dials.length ? STRIP + PAD : 0));
  });

  // Pede o estado das teclas ao trocar de página e quando a configuração muda.
  const watch = () => api.watch(page.id);
  $effect(() => {
    config;
    watch();
  });

  function open(id, from = null) {
    if (id === page.id) return;
    forward = true;
    const seen = trail.findIndex((t) => t.page === id); // Ir para uma página já aberta é voltar até ela.
    trail = id === home.id ? [] : seen >= 0 ? trail.slice(0, seen + 1) : [...trail, { page: id, from }];
  }
  function back() {
    forward = false;
    trail = trail.slice(0, -1);
  }

  /** A página nova cresce a partir da tecla tocada, e encolhe de volta para ela. */
  function zoom(node, _, { direction }) {
    const from = origin;
    if (from) node.style.transformOrigin = from;
    const entering = direction === 'in';
    const small = entering === forward ? 0.55 : 1.12;
    return {
      duration: calm.matches ? 0 : entering ? 300 : 160,
      easing: (t) => 1 - (1 - t) ** 3,
      css: (t) => `transform: scale(${small + (1 - small) * t}); opacity: ${t}`,
    };
  }
  let origin = '50% 50%';

  function press(item, hold) {
    if (item.kind.type === 'folder') {
      const size = (n) => span(n, cell, GAP);
      const at = (p, n) => p * (cell + GAP) + size(n) / 2;
      origin = `${at(item.x, item.w) + (area.w - size(page.cols)) / 2}px ${at(item.y, item.h) + (area.h - size(page.rows)) / 2}px`;
      return open(item.kind.page, item.id);
    }
    api.press(item.id, hold).catch((error) => action({ state: 'failed', item: item.id, error }));
  }

  async function light(item) {
    lights = {};
    await tick();
    const next = spill(page.items, item);
    for (const s of Object.values(next)) s.color = item.color;
    lights = next;
  }

  const timers = {};
  function action({ state, item, error }) {
    status = { ...status, [item]: { state, error } };
    clearTimeout(timers[item]);
    if (state === 'failed') failure = error;
    else if (state === 'started') failure = null;
    if (state !== 'started')
      timers[item] = setTimeout(() => {
        const { [item]: _, ...rest } = status;
        status = rest;
        if (failure === error) failure = null;
      }, state === 'failed' ? 5000 : 220);
  }

  const setLevel = latestOnly((item, value) => api.setLevel(item.id, value));

  onMount(() => {
    const stops = [
      api.on('config', (c) => {
        if (c.activeProfile !== config.activeProfile) trail = [];
        config = c;
        const ids = new Set(c.profiles.find((p) => p.id === c.activeProfile).pages.map((p) => p.id));
        if (trail.some((t) => !ids.has(t.page))) trail = [];
      }),
      api.on('state', (s) => (live = mergeLive(live, s))),
      api.on('shown', watch),
      api.on('action', action),
      api.on('nav', (n) => (n.to === 'back' ? back() : open(n.page))),
    ];
    Promise.all(stops).then(watch); // O primeiro pedido pode ter saído antes de os avisos estarem ligados.
    return () => stops.forEach((s) => s.then((stop) => stop()));
  });
</script>

<main style="padding:4px {PAD}px {PAD}px">
  <header data-tauri-drag-region>
    {#if stuck}
      <button class="btn quiet icon" onclick={back} aria-label="Voltar"><Icon name="chevron-left" /></button>
    {/if}
    {#if failure}
      <p class="failure" role="alert" title={failure}>{failure}</p>
    {:else}
      <p data-tauri-drag-region>{trail.length ? page.name : profile.name}</p>
    {/if}
    <strong data-tauri-drag-region>Stream Deck <i>Virtual</i></strong>
    <button class="btn quiet icon" onclick={() => api.openEditor()} aria-label="Abrir o editor"><Icon name="settings" size={16} /></button>
    <button class="btn quiet icon" onclick={() => api.hideDeck()} aria-label="Esconder o deck"><Icon name="x" size={16} /></button>
  </header>

  <div class="stage" style="width:{area.w}px; height:{area.h}px">
    {#key page.id}
      <div class="page" in:zoom out:zoom>
        <div class="grid" style="width:{span(page.cols, cell, GAP)}px; height:{span(page.rows, cell, GAP)}px">
          {#each page.items as item (item.id)}
            <div class="slot" style="left:{item.x * (cell + GAP)}px; top:{item.y * (cell + GAP)}px">
              <Keycap {item} {cell} gap={GAP} live={live[item.id]} status={status[item.id]} light={lights[item.id]} onpress={press} onlight={light} onlevel={setLevel} />
            </div>
          {/each}
        </div>
        {#if !page.items.length}<p class="empty">Esta página está vazia. Abra o editor para colocar teclas.</p>{/if}
      </div>
    {/key}
  </div>
  {#if dials.length}
    <div class="dials"><Strip {dials} {live} onlevel={setLevel} onpress={(d) => press(d, false)} /></div>
  {/if}
</main>

<style>
  main { height: 100%; background: radial-gradient(120% 90% at 50% 0, #2b2b2e, var(--case) 70%); box-shadow: inset 0 0 0 1px #ffffff14; }
  .dials { margin-top: var(--pad); }
  header { position: relative; display: flex; align-items: center; gap: 2px; height: var(--bar); }
  header p { flex: 1; min-width: 0; margin: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--ink-soft); font: 600 14px 'Barlow Semi Condensed', sans-serif; }
  header strong { position: absolute; left: 50%; translate: -50%; color: var(--ink); font: 600 14px 'Barlow Semi Condensed', sans-serif; letter-spacing: 0.06em; text-transform: uppercase; }
  header strong i { color: var(--ink-soft); font-style: normal; }
  header .failure { flex: 5; }
  header:has(.failure) strong { display: none; }
  header .failure { color: var(--fail); }
  header .btn { z-index: 1; min-height: 28px; width: 28px; color: var(--ink-soft); }
  .stage { position: relative; }
  .page { position: absolute; inset: 0; display: grid; place-items: center; }
  .grid { position: relative; grid-area: 1 / 1; }
  .slot { position: absolute; }
  .empty { grid-area: 1 / 1; max-width: 26ch; text-align: center; color: var(--ink-soft); }
</style>
