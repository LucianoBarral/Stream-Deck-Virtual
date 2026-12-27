<script>
  import { onMount } from 'svelte';
  import AutoProfile from './AutoProfile.svelte';
  import Devices from './Devices.svelte';
  import Icon from './Icon.svelte';
  import Inspector from './Inspector.svelte';
  import Keycap from './Keycap.svelte';
  import Obs from './Obs.svelte';
  import Presets from './Presets.svelte';
  import Strip from './Strip.svelte';
  import Updates from './Updates.svelte';
  import tokens from '../tokens.json';
  import { api, mergeLive, storeAppIcon } from './lib/api.js';
  import { drop, firstFree, fit, ink, isFree, newId, span } from './lib/grid.js';
  import { backKey, hasExit, layout, readyPages } from './lib/pages.js';

  let { initial } = $props();
  const GAP = tokens.size.gap;

  // svelte-ignore state_referenced_locally
  let config = $state.raw(initial.config);
  let live = $state.raw({});
  // svelte-ignore state_referenced_locally
  let message = $state.raw(initial.notice ? { text: initial.notice, bad: true } : null);
  let pageId = $state(null);
  let selected = $state(null);
  let status = $state.raw({});
  let undo = $state.raw([]);
  let redo = $state.raw([]);
  let preview = $state.raw(null);
  let stage = $state({ w: 600, h: 400 });
  let drag = $state.raw(null);
  let gridEl;
  let stripEl = $state.raw(null);
  let update = $state.raw(null); // versão deste app, e a que está pronta para instalar
  let busy = $state(null); // página pronta sendo montada

  let profile = $derived(config.profiles.find((p) => p.id === config.activeProfile));
  let page = $derived(profile.pages.find((p) => p.id === pageId) ?? profile.pages.find((p) => p.id === profile.home));
  let dial = $derived(profile.dials.find((d) => d.id === selected));
  let item = $derived(page.items.find((i) => i.id === selected) ?? dial);
  let cell = $derived(fit(stage.w - 80, stage.h - 158 - tokens.size.strip, page, GAP, 120));
  let pitch = $derived(cell + GAP);

  // ---- mudanças, desfazer e salvar ----

  let saveTimer, lastTag, lastAt = 0;

  /** Toda edição passa por aqui. Edições seguidas com a mesma `tag` viram um só passo de desfazer. */
  function change(fn, tag) {
    const next = structuredClone(config);
    fn(next);
    const joined = tag && tag === lastTag && Date.now() - lastAt < 900;
    if (!joined) undo = [...undo.slice(-99), config];
    [lastTag, lastAt] = [tag, Date.now()];
    redo = [];
    if (!message?.unsaved) message = null;
    config = next;
    queueSave();
  }
  function queueSave() {
    clearTimeout(saveTimer);
    saveTimer = setTimeout(save, 250);
  }
  async function save() {
    clearTimeout(saveTimer);
    saveTimer = null;
    try {
      await api.save(config);
      api.watch(page.id); // Uma tecla pode ter deixado de ter estado.
      if (message?.unsaved) message = null;
    } catch (e) {
      message = { text: `Não salvo: ${e}`, bad: true, unsaved: true };
    }
  }
  /** O app fecha e reabre, então a última edição precisa estar no disco. */
  async function installUpdate() {
    if (saveTimer) await save();
    if (message?.unsaved) return;
    say('Atualizando. O app volta em alguns segundos, na bandeja.');
    try { await api.installUpdate(); } catch (e) { say(String(e), true); }
  }
  function travel(from, to) {
    if (!from.length) return [from, to];
    const target = from.at(-1);
    const rest = [from.slice(0, -1), [...to, config]];
    config = target;
    lastTag = null;
    queueSave();
    return rest;
  }
  const doUndo = () => ([undo, redo] = travel(undo, redo));
  const doRedo = () => ([redo, undo] = travel(redo, undo));

  const profileIn = (c) => c.profiles.find((p) => p.id === profile.id);
  const pageIn = (c) => profileIn(c).pages.find((p) => p.id === page.id);
  const editItem = (fn, tag) => change((c) => fn([...pageIn(c).items, ...profileIn(c).dials].find((i) => i.id === selected)), tag && `${selected}-${tag}`);
  const say = (text, bad = false) => (message = { text, bad });

  // ---- teclas ----

  const palette = [
    { type: 'button', name: 'Botão', icon: 'square', hint: 'Abre apps, envia atalhos e macros' },
    { type: 'folder', name: 'Pasta', icon: 'folder', hint: 'Abre outra página de teclas' },
    { type: 'slider', name: 'Slider', icon: 'sliders-vertical', hint: 'Volume do Windows ou de um programa' },
    { type: 'knob', name: 'Knob', icon: 'gauge', hint: 'Volume em uma célula só' },
    { type: 'widget', name: 'Widget', icon: 'activity', hint: 'Relógio, timer, música, CPU ou memória' },
  ];

  const looks = {
    button: ['Novo botão', 'zap', '#7a5bd6'], folder: ['Nova pasta', 'folder', '#3aa878'],
    slider: ['Volume', 'volume-2', '#2a45f0'], knob: ['Volume', 'volume-2', '#2a45f0'], widget: ['', '', '#2f8fe5'],
  };

  const withPlace = (item, spot) => ({ id: newId(), w: 1, h: 1, ...spot, ...item });

  /** `what` é um tipo da lista ou uma tecla pronta da galeria. */
  function add(what, at) {
    const ready = typeof what === 'string' ? null : what;
    const type = ready?.kind.type ?? what;
    const wide = ready?.kind.show === 'nowPlaying' && (at ? isFree(page, { ...at, w: 2, h: 1 }) : firstFree(page, 2, 1));
    const size = { w: wide ? 2 : 1, h: type === 'slider' && page.rows > 1 && (!at || isFree(page, { ...at, w: 1, h: 2 })) ? 2 : 1 };
    let spot = at ?? firstFree(page, size.w, size.h);
    if (!spot) [size.h, spot] = [1, firstFree(page)];
    if (!spot) return say('A página está cheia. Aumente a grade ou exclua uma tecla.', true);
    const id = newId();
    const [label, icon, color] = looks[type];
    change((c) => {
      let kind = { type, target: 'masterVolume' };
      if (type === 'button') kind = { type, tap: [], hold: [] };
      if (type === 'widget') kind = { type, show: 'clock', minutes: 5 };
      if (type === 'folder') {
        const target = newId();
        profileIn(c).pages.push({ id: target, name: 'Nova pasta', cols: page.cols, rows: page.rows, items: [withPlace(backKey(), { x: 0, y: 0 })] });
        kind = { type, page: target };
      }
      pageIn(c).items.push({ id, ...spot, ...size, ...(ready ? structuredClone(ready) : { label, icon, color, kind }) });
    });
    selected = id;
  }
  const MAX_DIALS = 4;
  /** `ready` é um knob ou slider da galeria solto em cima da barra. */
  function addDial(ready) {
    if (profile.dials.length >= MAX_DIALS) return say(`A barra tem lugar para ${MAX_DIALS} knobs. Tire um para colocar outro.`, true);
    const id = newId();
    const [label, icon, color] = looks.knob;
    change((c) => {
      const dials = profileIn(c).dials;
      const look = ready ? structuredClone(ready) : { label, icon, color, kind: { target: 'masterVolume' } };
      dials.push({ id, x: dials.length, y: 0, w: 1, h: 1, ...look, kind: { type: 'knob', target: look.kind.target } });
    });
    selected = id;
  }

  const showStrip = (on) => { selected = null; change((c) => (profileIn(c).strip = on)); };
  function moveDial(id, to) {
    const from = profile.dials.findIndex((d) => d.id === id);
    if (from === to || to < 0 || to >= profile.dials.length) return;
    change((c) => { const { dials } = profileIn(c); dials.splice(to, 0, ...dials.splice(from, 1)); }, `order-${id}`);
  }

  function remove(id = selected) {
    change((c) => {
      const [p, own] = [pageIn(c), profileIn(c)];
      p.items = p.items.filter((i) => i.id !== id);
      own.dials = own.dials.filter((d) => d.id !== id);
    });
    if (selected === id) selected = null;
  }
  function duplicate() {
    const spot = firstFree(page, item.w, item.h);
    if (!spot) return say('Não há espaço livre para uma cópia deste tamanho.', true);
    const id = newId();
    change((c) => pageIn(c).items.push({ ...structuredClone(item), id, ...spot }));
    selected = id;
  }
  const place = (moves) => change((c) => { for (const i of pageIn(c).items) if (moves[i.id]) Object.assign(i, moves[i.id]); });

  // ---- arrastar ----

  /** `mode`: move uma tecla, redimensiona ou traz uma nova da lista. */
  function grab(e, mode, subject) {
    if (e.button !== 0) return;
    if (mode !== 'new') selected = subject.id;
    if (mode === 'resize') e.stopPropagation();
    drag = { mode, subject, sx: e.clientX, sy: e.clientY, dx: 0, dy: 0, on: false, result: null, rect: null };
  }
  function dragMove(e) {
    if (!drag) return;
    const dx = e.clientX - drag.sx, dy = e.clientY - drag.sy;
    if (!drag.on && Math.hypot(dx, dy) < 5) return;
    const s = drag.subject;
    const bar = stripEl?.getBoundingClientRect();
    if (drag.mode === 'dial') {
      moveDial(s.id, Math.min(profile.dials.length - 1, Math.max(0, Math.floor(((e.clientX - bar.left) / bar.width) * MAX_DIALS))));
      drag = { ...drag, dx, dy, on: true };
      return;
    }
    let rect, result = null;
    if (drag.mode === 'resize') {
      rect = { x: s.x, y: s.y, w: Math.max(1, s.w + Math.round(dx / pitch)), h: Math.max(1, s.h + Math.round(dy / pitch)) };
      if (isFree(page, rect, s.id)) result = { [s.id]: { w: rect.w, h: rect.h } };
    } else if (drag.mode === 'move') {
      rect = { x: s.x + Math.round(dx / pitch), y: s.y + Math.round(dy / pitch), w: s.w, h: s.h };
      result = drop(page, s, rect.x, rect.y);
    } else {
      const level = ['knob', 'slider'].includes(s.kind?.type ?? s);
      if (level && bar && e.clientX >= bar.left && e.clientX <= bar.right && e.clientY >= bar.top && e.clientY <= bar.bottom) {
        drag = { ...drag, dx, dy, on: true, rect: null, result: null, bar: true };
        return;
      }
      const r = gridEl.getBoundingClientRect();
      rect = { x: Math.floor((e.clientX - r.left) / pitch), y: Math.floor((e.clientY - r.top) / pitch), w: 1, h: 1 };
      if (isFree(page, rect)) result = { x: rect.x, y: rect.y };
    }
    const visible = rect.x >= 0 && rect.y >= 0 && rect.x + rect.w <= page.cols && rect.y + rect.h <= page.rows;
    drag = { ...drag, dx, dy, on: true, bar: false, rect: visible ? rect : null, result };
  }
  function dragEnd() {
    if (!drag) return;
    const { mode, on, result, subject, bar } = drag;
    drag = null;
    if (mode === 'new') {
      if (!on) add(subject);
      else if (bar) addDial(subject.kind ? subject : undefined);
      else if (result) add(subject, result);
    } else if (on && result) place(result);
  }

  // ---- páginas e perfis ----

  function openPage(id) {
    pageId = id;
    selected = null;
  }
  function addPage() {
    const id = newId();
    change((c) => profileIn(c).pages.push({ id, name: 'Nova página', cols: 5, rows: 3, items: [withPlace(backKey(), { x: 0, y: 0 })] }));
    openPage(id);
  }
  function addBack() {
    const spot = firstFree(page);
    if (!spot) return say('A página está cheia. Aumente a grade ou exclua uma tecla para caber o Voltar.', true);
    change((c) => pageIn(c).items.push(withPlace(backKey(), spot)));
  }
  /** Cria uma página pronta e, se couber, a pasta que a abre no início. */
  async function addReady(ready) {
    busy = ready.name;
    try {
      const [apps, obs] = await Promise.all([ready.app || ready.name === 'Meus apps' ? api.installedApps().catch(() => []) : [], ready.name === 'OBS' ? api.obs().catch(() => null) : null]);
      const { items, target } = layout(ready, { apps, scenes: obs?.scenes, inputs: obs?.inputs });
      if (items.length < 2) return say('Nenhum dos apps comuns foi encontrado neste PC.', true);
      const icons = new Map();
      for (const t of new Set([target, ...items.map((i) => i.app)].filter(Boolean))) {
        const hash = await storeAppIcon(t).catch(() => null); // Sem ícone próprio, fica o desenho.
        if (hash) icons.set(t, `img:${hash}`);
      }
      const names = new Set(profile.pages.map((p) => p.name));
      let name = ready.name;
      for (let n = 2; names.has(name); n++) name = `${ready.name} ${n}`;
      const [id, home] = [newId(), profile.pages.find((p) => p.id === profile.home)];
      const spot = firstFree(home);
      change((c) => {
        const p = profileIn(c);
        p.pages.push({ id, name, cols: ready.cols, rows: ready.rows, items: items.map(({ app, ...i }) => ({ ...structuredClone(i), id: newId(), icon: icons.get(app) ?? i.icon })) });
        if (spot) p.pages.find((x) => x.id === home.id).items.push(withPlace({ label: name, icon: icons.get(target) ?? ready.icon, color: ready.color, kind: { type: 'folder', page: id } }, spot));
      });
      openPage(id);
      say(spot ? `Página ${name} criada. A pasta que a abre está em ${home.name}.` : `Página ${name} criada, mas ${home.name} está cheia. Abra um espaço lá e coloque uma Pasta que leve a ela.`, !spot);
    } finally {
      busy = null;
    }
  }
  /** Remove a página e tudo que levava a ela. */
  function removePage() {
    const id = page.id;
    change((c) => {
      const p = profileIn(c);
      p.pages = p.pages.filter((x) => x.id !== id);
      for (const x of p.pages) {
        x.items = x.items.filter((i) => i.kind.page !== id);
        for (const i of x.items) if (i.kind.type === 'button') for (const k of ['tap', 'hold', 'alt']) i.kind[k] = (i.kind[k] ?? []).filter((s) => s.do !== 'page' || s.page !== id);
      }
    });
    openPage(null);
  }
  function resizeGrid(key, value) {
    const n = Math.min(12, Math.max(1, Math.round(+value || 1)));
    const [pos, size] = key === 'cols' ? ['x', 'w'] : ['y', 'h'];
    const need = Math.max(1, ...page.items.map((i) => i[pos] + i[size]));
    if (n < need) say(`Mova ou exclua as teclas da borda antes de reduzir para ${n}.`, true);
    change((c) => (pageIn(c)[key] = Math.max(n, need)));
  }
  function addProfile() {
    const [id, home] = [newId(), newId()];
    change((c) => {
      c.profiles.push({ id, name: 'Novo perfil', home, pages: [{ id: home, name: 'Início', cols: 5, rows: 3, items: [] }], dials: structuredClone(profile.dials).map((d) => ({ ...d, id: newId() })) });
      c.activeProfile = id;
    });
    openPage(null);
  }
  function removeProfile() {
    const id = profile.id;
    change((c) => {
      c.profiles = c.profiles.filter((p) => p.id !== id);
      c.activeProfile = c.profiles[0].id;
      for (const i of c.profiles.flatMap((p) => p.pages).flatMap((p) => p.items))
        if (i.kind.type === 'button') for (const k of ['tap', 'hold', 'alt']) i.kind[k] = (i.kind[k] ?? []).filter((s) => s.profile !== id);
    });
    openPage(null);
  }

  const attempt = (fn) => async () => {
    try { await fn(); } catch (e) { say(String(e), true); }
  };
  const exportProfile = attempt(async () => {
    await save();
    if (await api.exportProfile(profile.id)) say('Perfil exportado.');
  });
  const startImport = attempt(async () => {
    await save();
    preview = await api.previewImport();
  });
  const confirmImport = attempt(async () => {
    preview = null;
    const next = await api.confirmImport();
    undo = [...undo, config];
    config = next;
    openPage(null);
    say('Perfil importado.');
  });
  const test = attempt(async () => {
    if (saveTimer) await save();
    await api.press(selected);
  });

  function keydown(e) {
    if (e.target.closest('input, textarea, select') || preview) return;
    const ctrl = e.ctrlKey, k = e.key.toLowerCase();
    const arrow = { arrowleft: [-1, 0], arrowright: [1, 0], arrowup: [0, -1], arrowdown: [0, 1] }[k];
    if (ctrl && k === 'z' && !e.shiftKey) doUndo();
    else if (ctrl && (k === 'y' || (k === 'z' && e.shiftKey))) doRedo();
    else if (!item) return;
    else if (k === 'delete') remove();
    else if (k === 'escape') selected = null;
    else if (dial) {
      if (!arrow?.[0]) return;
      moveDial(selected, profile.dials.indexOf(dial) + arrow[0]);
    }
    else if (ctrl && k === 'd') duplicate();
    else if (arrow && e.shiftKey) {
      const size = { w: item.w + arrow[0], h: item.h + arrow[1] };
      if (isFree(page, { ...item, ...size }, item.id)) place({ [item.id]: size });
    } else if (arrow) {
      const moves = drop(page, item, item.x + arrow[0], item.y + arrow[1]);
      if (moves) place(moves);
    } else return;
    e.preventDefault();
  }

  $effect(() => {
    api.watch(page.id);
  });

  onMount(() => {
    const stops = [
      api.on('config', (c) => (config = { ...config, activeProfile: c.activeProfile, profileLocked: c.profileLocked })),
      api.on('state', (s) => (live = mergeLive(live, s))),
      api.on('action', ({ state, item: id, error }) => {
        status = { [id]: { state, error } };
        if (state === 'failed') say(error, true);
        if (state !== 'started') setTimeout(() => (status = {}), state === 'failed' ? 4000 : 220);
      }),
      api.on('update', (u) => (update = u)),
    ];
    api.updateInfo().then((u) => (update = u), console.error);
    Promise.all(stops).then(() => api.watch(page.id)); // O primeiro pedido pode ter saído antes de os avisos estarem ligados.
    return () => stops.forEach((s) => s.then((stop) => stop()));
  });
  const close = async () => { if (saveTimer) await save(); if (!message?.unsaved) api.close(); };
</script>

<svelte:window onkeydown={keydown} onpointermove={dragMove} onpointerup={dragEnd} onpointercancel={() => (drag = null)} />

<div class="app">
  <header data-tauri-drag-region>
    <strong data-tauri-drag-region>Stream Deck Virtual</strong>
    <button class="btn quiet icon" disabled={!undo.length} onclick={doUndo} aria-label="Desfazer" title="Desfazer (Ctrl+Z)"><Icon name="undo-2" /></button>
    <button class="btn quiet icon" disabled={!redo.length} onclick={doRedo} aria-label="Refazer" title="Refazer (Ctrl+Y)"><Icon name="redo-2" /></button>
    <p class:bad={message?.bad} role="status" data-tauri-drag-region>{message?.text ?? ''}</p>
    {#if message && !message.unsaved}<button class="btn quiet icon" onclick={() => (message = null)} aria-label="Fechar aviso"><Icon name="x" size={14} /></button>{/if}
    {#if update?.ready}<button class="btn" onclick={installUpdate}><Icon name="refresh-cw" size={15} /> Atualizar para {update.ready}</button>{/if}
    <button class="btn main" onclick={() => api.showDeck()}>Mostrar o deck</button>
    <span class="win">
      <button class="btn quiet icon" onclick={api.minimize} aria-label="Minimizar"><Icon name="minus" size={16} /></button>
      <button class="btn quiet icon" onclick={api.toggleMaximize} aria-label="Maximizar"><Icon name="square" size={13} /></button>
      <button class="btn quiet icon" onclick={close} aria-label="Fechar"><Icon name="x" size={17} /></button>
    </span>
  </header>

  <nav>
    <label class="field"><span>Perfil</span>
      <select value={profile.id} onchange={(e) => { const id = e.target.value; change((c) => (c.activeProfile = id)); openPage(null); }}>
        {#each config.profiles as p}<option value={p.id}>{p.name}</option>{/each}
      </select>
    </label>
    <div class="row">
      <button class="btn quiet" onclick={addProfile}><Icon name="plus" size={16} /> Novo</button>
      <button class="btn quiet" onclick={startImport}>Importar</button>
    </div>

    <h2>Páginas</h2>
    <div class="list">
      {#each profile.pages as p (p.id)}
        <button class="page" class:on={p.id === page.id} aria-current={p.id === page.id ? 'page' : undefined} onclick={() => openPage(p.id)}>
          <Icon name={p.id === profile.home ? 'house' : 'folder'} size={16} /><span>{p.name}</span><small>{p.items.length}</small>
        </button>
      {/each}
    </div>
    <button class="btn quiet start" onclick={addPage}><Icon name="plus" size={16} /> Nova página</button>

    <h2>Páginas prontas</h2>
    <div class="ready">
      {#each readyPages as p}
        <button title={p.hint} disabled={!!busy} onclick={() => addReady(p)}>
          <span style="--c:{p.color}; --on:{ink(p.color)}"><Icon name={p.icon} size={17} /></span>{busy === p.name ? 'Montando…' : p.name}
        </button>
      {/each}
    </div>

    <h2>Peças</h2>
    <div class="palette">
      {#each palette as p}
        <button title={p.hint} onpointerdown={(e) => grab(e, 'new', p.type)} onkeydown={(e) => e.key === 'Enter' && add(p.type)}><Icon name={p.icon} size={20} />{p.name}</button>
      {/each}
    </div>

    <h2>Teclas prontas</h2>
    <Presets ongrab={(e, p) => grab(e, 'new', p)} onadd={add} />
  </nav>

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <main bind:clientWidth={stage.w} bind:clientHeight={stage.h} onpointerdown={(e) => e.target.closest('.slot, .dials') || (selected = null)}>
    <div class="deck">
      <strong class="brand">Stream Deck <i>Virtual</i></strong>
      <div class="grid" bind:this={gridEl} style="width:{span(page.cols, cell, GAP)}px; height:{span(page.rows, cell, GAP)}px">
        {#each { length: page.cols * page.rows } as _, n}
          <i class="hole" style="width:{cell}px; height:{cell}px; left:{(n % page.cols) * pitch}px; top:{Math.floor(n / page.cols) * pitch}px"></i>
        {/each}
        {#if drag?.on && drag.rect}
          <i class="target" class:bad={!drag.result} style="left:{drag.rect.x * pitch}px; top:{drag.rect.y * pitch}px; width:{span(drag.rect.w, cell, GAP)}px; height:{span(drag.rect.h, cell, GAP)}px"></i>
        {/if}
        {#each page.items as i (i.id)}
          {@const moving = drag?.on && drag.mode === 'move' && drag.subject.id === i.id}
          <div class="slot" class:on={i.id === selected} class:moving role="button" tabindex="0" aria-label="Editar {i.label || 'tecla sem nome'}"
            style="transform: translate({i.x * pitch + (moving ? drag.dx : 0)}px, {i.y * pitch + (moving ? drag.dy : 0)}px)"
            onpointerdown={(e) => grab(e, 'move', i)} onfocus={() => (selected = i.id)}
            ondblclick={() => i.kind.type === 'folder' && openPage(i.kind.page)}>
            <Keycap item={i} {cell} gap={GAP} live={live[i.id]} status={status[i.id]} inert />
            {#if i.id === selected}<i class="handle" title="Arraste para mudar o tamanho" onpointerdown={(e) => grab(e, 'resize', i)}></i>{/if}
          </div>
        {/each}
      </div>
      <div class="dials">
        {#if profile.strip === false}
          <button class="bring" onclick={() => showStrip(true)}><Icon name="plus" size={16} /> Colocar a barra de knobs</button>
        {:else}
          <div bind:this={stripEl}>
            <Strip dials={profile.dials} {live} {selected} dropping={drag?.bar} moving={drag?.on && drag.mode === 'dial' ? drag.subject.id : null}
              onselect={(id) => (selected = id)} onadd={() => addDial()} onremove={remove} ongrab={(e, d) => grab(e, 'dial', d)} />
          </div>
          <button class="btn quiet hide" onclick={() => showStrip(false)}>Tirar a barra do deck</button>
        {/if}
      </div>
    </div>
    {#if !page.items.length}<p class="empty">Página vazia. Arraste um botão da lista ao lado.</p>{/if}
  </main>

  <aside>
    {#if item}
      {#key item.id}
        <Inspector {item} fixed={!!dial} {profile} profiles={config.profiles} onchange={editItem} onremove={() => remove()} onduplicate={duplicate} ontest={test} onopen={openPage} onerror={(t) => say(t, true)} />
      {/key}
    {:else}
      <h2>Página</h2>
      <label class="field"><span>Nome</span><input value={page.name} maxlength="40" oninput={(e) => change((c) => (pageIn(c).name = e.target.value), 'page-name')} /></label>
      <div class="row">
        <label class="field"><span>Colunas</span><input type="number" min="1" max="12" value={page.cols} onchange={(e) => { resizeGrid('cols', e.target.value); e.target.value = page.cols; }} /></label>
        <label class="field"><span>Linhas</span><input type="number" min="1" max="12" value={page.rows} onchange={(e) => { resizeGrid('rows', e.target.value); e.target.value = page.rows; }} /></label>
      </div>
      {#if !hasExit(profile, page.id)}
        <p class="caption">Esta página não tem tecla para voltar, então o deck mostra uma seta no topo.</p>
        <button class="btn start" onclick={addBack}><Icon name="arrow-left" size={16} /> Pôr a tecla Voltar</button>
      {/if}
      {#if page.id !== profile.home}<button class="btn danger start" onclick={removePage}>Excluir esta página</button>{/if}

      <h2>Perfil</h2>
      <label class="field"><span>Nome</span><input value={profile.name} maxlength="40" oninput={(e) => change((c) => (profileIn(c).name = e.target.value), 'profile-name')} /></label>
      <div class="row">
        <button class="btn" onclick={exportProfile}>Exportar</button>
        <button class="btn danger" disabled={config.profiles.length < 2} onclick={removeProfile}>Excluir perfil</button>
      </div>

      <AutoProfile apps={profile.apps ?? []} locked={config.profileLocked}
        onapps={(apps) => change((c) => (profileIn(c).apps = apps))} onlock={(on) => change((c) => (c.profileLocked = on))} />

      <Obs onmessage={say} />

      <Devices onmessage={say} />

      <h2>Deck na tela</h2>
      <label class="field"><span>Atalho para mostrar ou esconder</span>
        <input value={config.hotkey} onchange={(e) => { const v = e.target.value.trim(); change((c) => (c.hotkey = v)); }} />
      </label>

      <Updates info={update} onmessage={say} />
    {/if}
  </aside>
</div>

{#if preview}
  <div class="veil">
    <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="import-title">
      <h2 id="import-title">Importar "{preview.name}"?</h2>
      {#if preview.risks.length}
        <p>As teclas deste perfil podem fazer isto no seu PC. Importe só se você confia em quem o criou.</p>
        <ul>{#each preview.risks as r}<li>{r}</li>{/each}</ul>
      {:else}<p>Este perfil não abre programas nem envia teclas.</p>{/if}
      <div class="row end">
        <!-- svelte-ignore a11y_autofocus -->
        <button class="btn" autofocus onclick={() => (preview = null)}>Cancelar</button>
        <button class="btn main" onclick={confirmImport}>Importar perfil</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .app { height: 100%; display: grid; grid-template: 48px minmax(0, 1fr) / 264px minmax(0, 1fr) 328px; }
  header { grid-column: 1 / -1; display: flex; align-items: center; gap: 4px; padding: 0 8px 0 16px; border-bottom: 1px solid var(--line); }
  header strong { margin-right: 14px; font: 600 16px 'Barlow Semi Condensed', sans-serif; }
  header p { flex: 1; min-width: 0; margin: 0 8px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--ink-soft); }
  header p.bad { color: var(--fail); }
  .win { display: flex; margin-left: 10px; }
  nav, aside { display: flex; flex-direction: column; gap: 12px; padding: 16px; overflow-y: auto; background: var(--case-high); }
  h2 { margin: 10px 0 0; font-size: 15px; font-weight: 600; }
  aside h2:first-child { margin-top: 0; }
  .row { display: flex; gap: 6px; }
  .end { justify-content: flex-end; }
  .start { align-self: flex-start; }
  .list { display: grid; gap: 2px; }
  .page { display: flex; align-items: center; gap: 8px; min-height: 34px; padding: 0 10px; border: 0; border-radius: 8px; background: none; color: var(--ink-soft); text-align: left; }
  .page span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .page:hover { background: var(--cap); }
  .page.on { background: var(--cap); color: var(--ink); }
  .palette { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; }
  .palette button { display: grid; justify-items: center; align-content: center; gap: 5px; height: 62px; padding: 0; border: 0; border-radius: 12px; background: var(--cap); font-size: 13px; cursor: grab; touch-action: none; }

  .ready { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px; }
  .ready button { display: flex; align-items: center; gap: 7px; min-width: 0; min-height: 40px; padding: 0 4px 0 6px; border: 0; border-radius: 10px; background: var(--cap); text-align: left; font: 600 14px/1.1 "Barlow Semi Condensed", sans-serif; }
  .ready button:hover:not(:disabled) { background: var(--cap-high); }
  .ready span { display: grid; place-items: center; flex: none; width: 28px; height: 28px; border-radius: 8px; background: var(--c); color: var(--on); }

  main { position: relative; display: grid; place-items: center; overflow: hidden; }
  .deck { display: grid; justify-items: center; gap: 16px; min-width: 520px; padding: 16px 24px 22px; border-radius: 34px; background: radial-gradient(120% 90% at 50% 0, #303033, #19191a 70%); box-shadow: inset 0 1px #ffffff2e, inset 0 0 0 1px #ffffff0d, 0 30px 50px -14px #000; }
  .brand { font: 600 15px/1 'Barlow Semi Condensed', sans-serif; letter-spacing: 0.06em; text-transform: uppercase; }
  .brand i { color: var(--ink-soft); font-style: normal; }
  .dials { display: grid; width: 100%; }
  .hide { justify-self: center; min-height: 28px; margin-top: 8px; color: var(--ink-soft); }
  .bring { display: flex; align-items: center; justify-content: center; gap: 8px; height: 56px; border: 2px dashed #46464b; border-radius: 16px; background: none; color: var(--ink-soft); }
  .bring:hover { color: var(--ink); }
  .grid { position: relative; }
  .hole, .target { position: absolute; border-radius: var(--radius); }
  .hole { background: var(--well); opacity: 0.55; }
  .target { border: 2px solid var(--ok); }
  .target.bad { border: 2px dashed var(--fail); }
  .slot { position: absolute; border-radius: var(--radius); cursor: grab; transition: transform var(--move-ms) var(--move); touch-action: none; }
  .slot.on { outline: 2px solid var(--ink); outline-offset: 2px; z-index: 1; }
  .slot.moving { z-index: 2; transition: none; cursor: grabbing; opacity: 0.88; }
  .handle { position: absolute; right: -8px; bottom: -8px; width: 18px; height: 18px; border: 3px solid var(--case); border-radius: 50%; background: var(--ink); cursor: nwse-resize; }
  .empty { position: absolute; bottom: 20px; margin: 0; color: var(--ink-soft); }

  .veil { position: fixed; inset: 0; display: grid; place-items: center; background: #0009; }
  .dialog { display: grid; gap: 12px; width: min(520px, 90vw); padding: 22px; border: 1px solid var(--line); border-radius: 16px; background: var(--case-high); }
  .dialog h2, .dialog p { margin: 0; }
  .dialog ul { max-height: 240px; margin: 0; padding: 10px 10px 10px 26px; overflow-y: auto; border-radius: 10px; background: var(--well); overflow-wrap: anywhere; }
</style>
