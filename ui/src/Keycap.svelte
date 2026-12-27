<script>
  import Icon from './Icon.svelte';
  import Icons from './Icons.svelte';
  import Widget from './Widget.svelte';
  import { metal } from './Strip.svelte';
  import { ink, span } from './lib/grid.js';

  /**
   * Uma tecla. Só desenha e traduz gestos: quem decide o que acontece é quem a usa.
   * `live` é o estado que vem do PC: valor, texto, acesa ou indisponível.
   * `inert` desliga os gestos, para o editor poder arrastar.
   */
  let { item, cell, gap, live = null, status = null, light = null, inert = false, onpress, onlight, onlevel } = $props();

  const HOLD_MS = 450;
  let el, glow;
  let down = $state(false);
  let dragValue = $state(null);
  let timer;

  let kind = $derived(item.kind);
  let isLevel = $derived(kind.type === 'slider' || kind.type === 'knob');
  let value = $derived(dragValue ?? live?.value ?? 0);
  let vertical = $derived(item.h >= item.w);
  let w = $derived(span(item.w, cell, gap));
  let h = $derived(span(item.h, cell, gap));
  let side = $derived(Math.min(w, h));
  let widget = $derived(kind.type === 'widget');
  let toggles = $derived(kind.type === 'button' && live?.on !== undefined);
  let lit = $derived((toggles || kind.show === 'timer') && live?.on);
  let clicks = $derived(['timer', 'stopwatch', 'counter'].includes(kind.show));
  let still = $derived(widget && !clicks && kind.show !== 'nowPlaying');
  let dark = $derived(isLevel || widget);
  let holds = $derived(clicks || (kind.type === 'button' && kind.hold.length > 0));
  let percent = $derived(Math.round(value * 100));

  // A luz da vizinha só mexe em opacidade e termina sozinha.
  $effect(() => {
    if (!light || !glow) return;
    glow.animate([{ opacity: 0 }, { opacity: light.power * 0.55, offset: 0.25 }, { opacity: 0 }], {
      duration: 520, delay: light.delay, easing: 'ease-out',
    });
  });

  function fire(hold) {
    onpress?.(item, hold);
  }

  function start(e) {
    if (inert || still || (e.button ?? 0) !== 0) return;
    el.setPointerCapture?.(e.pointerId);
    down = true;
    if (isLevel) return move(e);
    onlight?.(item);
    // Sem toque longo configurado, dispara já ao apertar: é o caminho de menor latência.
    if (holds) timer = setTimeout(() => { timer = null; onlight?.(item); fire(true); }, HOLD_MS);
    else fire(false);
  }

  let last, turned;
  function move(e) {
    if (!down || !isLevel) return;
    if (kind.type === 'knob') {
      const at = e.clientX - e.clientY;
      if (last === undefined) [last, turned] = [at, false];
      if (!turned && Math.abs(at - last) < 4) return;
      turned = true;
      set(value + (at - last) / 200);
      last = at;
      return;
    }
    const r = el.getBoundingClientRect();
    const inset = 14;
    set(vertical ? (r.bottom - inset - e.clientY) / (r.height - inset * 2) : (e.clientX - r.left - inset) / (r.width - inset * 2));
  }

  function set(v) {
    dragValue = Math.min(1, Math.max(0, v));
    onlevel?.(item, dragValue);
  }

  function end(e) {
    if (!down) return;
    down = false;
    if (kind.type === 'knob' && !turned && e.type === 'pointerup') fire(false); // Sem girar, conta como apertar.
    last = undefined;
    dragValue = null;
    if (timer) {
      clearTimeout(timer);
      timer = null;
      if (e.type === 'pointerup') fire(false);
    }
  }

  function keydown(e) {
    if (inert || still || (e.repeat && !isLevel)) return;
    const step = { ArrowUp: 0.05, ArrowRight: 0.05, ArrowDown: -0.05, ArrowLeft: -0.05 }[e.key];
    if (isLevel && step) {
      e.preventDefault();
      onlevel?.(item, Math.min(1, Math.max(0, value + step)));
    } else if (!isLevel && (e.key === 'Enter' || e.key === ' ')) {
      e.preventDefault();
      onlight?.(item);
      fire(e.shiftKey);
    }
  }

  function wheel(e) {
    if (inert || !isLevel) return;
    onlevel?.(item, Math.min(1, Math.max(0, value - Math.sign(e.deltaY) * 0.02)));
  }

</script>

<div
  bind:this={el}
  class="key {kind.type} {status?.state ?? ''}"
  class:down
  class:dark
  class:toggles
  class:lit
  class:off={live?.off && !widget}
  class:ring={kind.show === 'timer' && live?.on}
  class:muted={isLevel && live?.on}
  style="--c:{item.color}; --on:{ink(item.color)}; width:{w}px; height:{h}px"
  role={isLevel ? 'slider' : still ? 'img' : 'button'}
  tabindex={inert || still ? -1 : 0}
  aria-label={[item.label, widget && live?.text].filter(Boolean).join(' ') || 'Tecla sem nome'}
  aria-pressed={toggles ? live.on : undefined}
  aria-valuemin={isLevel ? 0 : undefined}
  aria-valuemax={isLevel ? 100 : undefined}
  aria-valuenow={isLevel ? percent : undefined}
  title={status?.error}
  onpointerdown={start}
  onpointermove={move}
  onpointerup={end}
  onpointercancel={end}
  onkeydown={keydown}
  onwheel={wheel}
>
  <div class="cap">
    {#if kind.type === 'slider'}
      <div class="track"><div class="fill" style:transform={vertical ? `scaleY(${value})` : `scaleX(${value})`} class:across={!vertical}></div></div>
    {/if}
    {#if widget}<Widget {item} {w} {h} {live} />{:else}
    <div class="face">
      {#if status?.state === 'failed'}
        <Icon name="triangle-alert" size={Math.round(side * 0.4)} />
      {:else if kind.type === 'knob'}
        {@render metal(value, Math.round(Math.min(w, h) * 0.36), live?.off)}
      {:else}
        <Icons {item} {side} wide={w > h * 1.8} now={live?.icon} />
      {/if}
      {#if isLevel}
        <span class="value">{dragValue !== null && turned !== false ? `${percent}%` : (live?.text ?? '')}</span>
      {/if}
      {#if item.label && cell > 52}<span class="label" class:short={item.icons?.length > 2}>{item.label}</span>{/if}
    </div>
    {/if}
    {#if kind.type === 'folder'}<i class="tab"></i>{/if}
    <i class="glow" bind:this={glow} style:background={light ? `radial-gradient(circle at ${light.x}% ${light.y}%, ${light.color}, transparent 115%)` : null}></i>
  </div>
</div>

<style>
  /* Moldura preta de vidro em volta de uma tela pequena, como a tecla do aparelho. */
  .key { position: relative; padding: 4px; border-radius: var(--radius); background: #050506; box-shadow: 0 0 0 1px #36363a, 0 1px 0 1px #4a4a4f, 0 4px 8px #0009; touch-action: none; }
  .cap {
    position: relative; width: 100%; height: 100%; overflow: hidden;
    border-radius: calc(var(--radius) - 4px);
    background: linear-gradient(165deg, color-mix(in srgb, var(--c) 86%, #fff), var(--c) 42%, color-mix(in srgb, var(--c) 78%, #000));
    transition: transform var(--press-ms) var(--press);
  }
  .dark .cap { background: linear-gradient(165deg, #1b1c20, #0c0d0f 50%); }
  /* O reflexo do vidro fica por cima de tudo, até das capas de disco. */
  .cap::after {
    content: ''; position: absolute; inset: 0; border-radius: inherit; pointer-events: none;
    background: linear-gradient(172deg, #ffffff24, transparent 34%);
    box-shadow: inset 0 0 0 1px #ffffff2b, inset 0 -7px 9px -8px #ffffff8c;
  }
  /* Apertar só muda a opacidade de uma camada pronta. */
  .cap::before { content: ''; position: absolute; inset: 0; background: #fff; opacity: 0; transition: opacity 260ms ease-out; }
  .toggles:not(.lit) .cap::before { background: #000; opacity: 0.34; }
  .key:not(.slider, .knob, .toggles):hover .cap::before { opacity: 0.07; }
  .key.down .cap { transform: translateY(2px) scale(0.955); transition-duration: 60ms; transition-timing-function: ease-out; }
  .key.slider.down .cap, .key.knob.down .cap { transform: translateY(1px); }
  .key.down:not(.slider, .knob) .cap::before, .key.started .cap::before { background: #fff; opacity: 0.3; transition-duration: 40ms; }
  .key.lit { background: #fff; box-shadow: 0 0 16px color-mix(in srgb, var(--c) 80%, #fff); }

  .face {
    position: absolute; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 6px;
    padding: 6px; color: var(--on); pointer-events: none;
  }
  .dark .face { color: var(--c); }
  .label {
    max-width: 100%; color: var(--on); text-align: center;
    font: 600 13px/1.08 'Barlow Semi Condensed', sans-serif;
    display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden;
  }
  .label.short { -webkit-line-clamp: 1; line-clamp: 1; }
  .dark .label { color: var(--ink); }
  .value { color: var(--ink); font: 600 15px/1 'Barlow Semi Condensed', sans-serif; font-variant-numeric: tabular-nums; }

  .tab { position: absolute; top: 0; right: 0; width: 20px; height: 20px; background: linear-gradient(45deg, transparent 50%, var(--on) 50%); opacity: 0.45; }
  .glow { position: absolute; inset: 0; opacity: 0; pointer-events: none; }

  .track { position: absolute; inset: 0; }
  .fill { width: 100%; height: 100%; transform-origin: bottom; background: linear-gradient(var(--c), color-mix(in srgb, var(--c) 62%, #000)); }
  .fill.across { transform-origin: left; }
  .slider .face { color: #fff; }
  .slider .label, .slider .value { text-shadow: 0 1px 3px #000b; }
  .muted .fill { opacity: 0.3; }
  .muted .value { color: var(--fail); }
  .off .face, .off .track { opacity: 0.45; }
  /* O timer terminado pisca por alguns segundos e depois fica aceso, sem gastar mais quadros. */
  .key.ring { animation: ring 700ms ease-in-out 8 alternate; }
  @keyframes ring { to { background: var(--c); } }

  .key.failed { background: var(--fail); box-shadow: 0 0 14px var(--fail); }
  .key.done { background: #fff; }
</style>
