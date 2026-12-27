<script module>
  export { metal };
</script>

<script>
  import Icon from './Icon.svelte';
  import { iconsOf } from './lib/grid.js';

  /**
   * A faixa do deck: uma tela com os níveis e um knob de metal embaixo de cada um.
   * Com `onselect`, vira a versão do editor: clicar escolhe o knob, arrastar muda a ordem, e as vagas livres aparecem.
   */
  let { dials, live, onlevel, onpress, onselect, onadd, onremove, ongrab, moving = null, dropping = false, selected = null } = $props();
  const SLOTS = 4;

  let drag = $state(null); // { id, value, x, y, moved }
  let value = (d) => (drag?.id === d.id ? drag.value : (live[d.id]?.value ?? 0));
  let words = (d) => (drag?.id === d.id && drag.moved ? `${Math.round(drag.value * 100)}%` : (live[d.id]?.text ?? ''));
  const clamp = (v) => Math.min(1, Math.max(0, v));

  function start(e, d) {
    if (onselect) return ongrab(e, d);
    if (e.button !== 0) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    drag = { id: d.id, value: value(d), x: e.clientX, y: e.clientY, moved: false };
  }
  function move(e, d) {
    if (drag?.id !== d.id) return;
    const turn = e.clientX - drag.x - (e.clientY - drag.y);
    if (!drag.moved && Math.abs(turn) < 4) return;
    drag = { ...drag, x: e.clientX, y: e.clientY, moved: true, value: clamp(drag.value + turn / 200) };
    onlevel(d, drag.value);
  }
  /** Sem girar, soltar conta como apertar o knob. */
  function end(e, d) {
    if (drag?.id !== d.id) return;
    if (!drag.moved && e.type === 'pointerup') onpress(d);
    drag = null;
  }
  function keydown(e, d) {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      return onselect ? onselect(d.id) : onpress(d);
    }
    const step = { ArrowUp: 0.02, ArrowRight: 0.02, ArrowDown: -0.02, ArrowLeft: -0.02 }[e.key];
    if (!step || onselect) return;
    e.preventDefault();
    onlevel(d, clamp(value(d) + step));
  }
</script>

{#snippet metal(v, size, off = false)}
  <span class="metal" class:off style="width:{size}px; height:{size}px; --turn:{v * 270 - 135}deg"><i></i></span>
{/snippet}

<div class="strip" class:dropping style="--n:{onselect ? SLOTS : dials.length}">
  <div class="glass"></div>
  <div class="tray"></div>
  {#each dials as d (d.id)}
    {@const s = live[d.id]}
    <div class="dial" class:on={d.id === selected} class:moving={d.id === moving} class:off={s?.off} class:muted={s?.on} style="--c:{d.color}"
      role="slider" tabindex="0" aria-label={d.label || 'Knob sem nome'} aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(value(d) * 100)} aria-valuetext={words(d)}
      onpointerdown={(e) => start(e, d)} onpointermove={(e) => move(e, d)} onpointerup={(e) => end(e, d)} onpointercancel={(e) => end(e, d)}
      onkeydown={(e) => keydown(e, d)} onwheel={(e) => onselect || onlevel(d, clamp(value(d) - Math.sign(e.deltaY) * 0.02))}>
      <div class="level">
        <span class="name">{d.label}</span>
        <span class="icons">{#each iconsOf(d, s?.icon) as name}<Icon {name} size={iconsOf(d).length > 1 ? 16 : 22} />{/each}</span>
        <b>{words(d)}</b>
        <span class="bar"><i style:transform="scaleX({value(d)})"></i></span>
      </div>
      {@render metal(value(d), 52, s?.off)}
      {#if onselect}
        <button class="out" aria-label="Tirar {d.label || 'este knob'} da barra" title="Tirar da barra" onpointerdown={(e) => e.stopPropagation()} onkeydown={(e) => e.stopPropagation()} onclick={() => onremove(d.id)}><Icon name="x" size={14} /></button>
      {/if}
    </div>
  {/each}
  {#if onselect}
    {#each { length: SLOTS - dials.length } as _}
      <button class="dial add" onclick={onadd}><span class="level">Adicionar knob</span><span class="vacant"><Icon name="plus" /></span></button>
    {/each}
  {/if}
</div>

<style>
  .strip { position: relative; display: grid; grid-template-columns: repeat(var(--n), minmax(0, 1fr)); height: var(--strip); }
  .glass, .tray { position: absolute; left: 0; right: 0; }
  .glass { top: 0; height: 52px; border-radius: 8px; background: linear-gradient(100deg, #15181d, #0b0c0f 45%, #14171c); box-shadow: 0 0 0 3px #050506, 0 0 0 4px #2f2f33; }
  .tray { bottom: 0; height: 70px; border-radius: 24px; background: linear-gradient(#08080a, #19191b); box-shadow: inset 0 5px 12px #000, 0 1px #ffffff12; }

  .dial { position: relative; display: flex; flex-direction: column; align-items: center; justify-content: space-between; min-width: 0; padding: 0 0 9px; border: 0; border-radius: 12px; background: none; color: var(--ink); cursor: grab; touch-action: none; }
  .dial:active { cursor: grabbing; }
  .dial.on { outline: 2px solid var(--signal); outline-offset: 3px; }
  .level { display: grid; grid-template: 16px 24px / auto minmax(0, 1fr); gap: 1px 8px; align-items: center; width: 100%; height: 52px; padding: 5px 12px; }
  .name { grid-column: 1 / -1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: #c9cbd0; font: 600 12px/1.25 'Barlow Semi Condensed', sans-serif; }
  .level :global(svg), .level :global(img) { color: var(--c); }
  b { grid-area: 2 / 2; align-self: start; overflow: hidden; white-space: nowrap; text-align: right; font: 600 14px/1 'Barlow Semi Condensed', sans-serif; font-variant-numeric: tabular-nums; }
  .bar { grid-area: 2 / 2; align-self: end; height: 4px; overflow: hidden; border-radius: 2px; background: #3b3e45; }
  .bar i { display: block; height: 100%; border-radius: 2px; background: #fff; transform-origin: left; }
  .muted .bar i { background: var(--fail); }
  .off .level { opacity: 0.5; }

  .icons { display: flex; gap: 3px; min-width: 22px; }
  .moving { opacity: 0.6; }
  .dropping .glass { box-shadow: 0 0 0 3px #050506, 0 0 0 5px var(--ok); }
  .out { position: absolute; right: 6px; bottom: 6px; display: grid; place-items: center; width: 24px; height: 24px; padding: 0; border: 0; border-radius: 50%; background: var(--cap-high); color: var(--ink-soft); opacity: 0; }
  .dial:hover .out, .dial.on .out, .out:focus-visible { opacity: 1; }
  .out:hover { background: var(--fail); color: #fff; }

  .add { cursor: pointer; }
  .add .level { display: grid; place-items: center; grid-template: none; color: var(--ink-soft); font: 600 12px 'Barlow Semi Condensed', sans-serif; }
  .vacant { display: grid; place-items: center; width: 52px; height: 52px; border: 2px dashed #46464b; border-radius: 50%; color: var(--ink-soft); }

  /* Só a camada do traço gira. O metal e o serrilhado são um desenho parado. */
  .metal { position: relative; display: block; flex: none; border-radius: 50%; background: repeating-conic-gradient(#2c2f32 0 3deg, #a3aaae 3deg 6deg); box-shadow: 0 7px 12px -2px #000d, 0 0 0 2px #0a0a0b; }
  .metal::before { content: ''; position: absolute; inset: 7%; border-radius: 50%; background: conic-gradient(from 25deg, #eef1f2, #98a1a6 12%, #dde2e4 25%, #7d868b 40%, #e6eaeb 52%, #949da2 65%, #dce1e3 78%, #868f94 90%, #eef1f2); box-shadow: inset 0 1px 1px #fff9, inset 0 -1px 2px #0006; }
  .metal i { position: absolute; inset: 0; transform: rotate(var(--turn)); }
  .metal i::after { content: ''; position: absolute; top: 12%; left: calc(50% - 1.5px); width: 3px; height: 22%; border-radius: 2px; background: #17181a; }
  .metal.off { filter: brightness(0.6); }
</style>
