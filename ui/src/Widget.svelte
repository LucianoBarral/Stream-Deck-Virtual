<script>
  import Icon from './Icon.svelte';
  import { coverUrl } from './lib/api.js';

  /** O conteúdo de uma tecla de informação. `live` vem do PC. Relógio e contagem andam aqui. */
  let { item, w, h, live } = $props();

  let show = $derived(item.kind.show);
  let wide = $derived(w > h * 1.5);
  let dial = $derived(['cpu', 'gpu', 'ram', 'disk', 'battery', 'timer'].includes(show));
  let clocks = $derived(show === 'clock' || show === 'analog');
  let now = $state(Date.now());

  // Acorda só quando o texto muda: a cada minuto no relógio, a cada segundo no timer andando.
  $effect(() => {
    const step = clocks ? 60_000 : live?.run ? 1000 : 0; // `run` só existe no timer e no cronômetro.
    if (!step) return;
    const target = show === 'timer' ? live.ends : 0;
    let id;
    const tick = () => {
      now = Date.now();
      const rest = target ? (target - now) % step : step - ((now - (live?.up ? live.ends : 0)) % step);
      if (!target || target > now) id = setTimeout(tick, rest + 15);
    };
    tick();
    return () => clearTimeout(id);
  });

  let left = $derived(live?.run ? Math.max(0, live.ends - now) : (live?.left ?? 0));
  let passed = $derived(live?.run ? Math.max(0, now - live.ends) : (live?.left ?? 0));
  let value = $derived(show === 'timer' ? Math.min(1, left / (item.kind.minutes * 60_000)) : (live?.value ?? 0));

  function clock(ms) {
    const s = live?.up ? Math.floor(ms / 1000) : Math.ceil(ms / 1000);
    const two = (n) => String(n).padStart(2, '0');
    const [hh, mm] = [Math.floor(s / 3600), Math.floor(s / 60) % 60];
    return hh ? `${hh}:${two(mm)}:${two(s % 60)}` : `${mm}:${two(s % 60)}`;
  }
  const time = new Intl.DateTimeFormat('pt-BR', { hour: '2-digit', minute: '2-digit' });
  const date = new Intl.DateTimeFormat('pt-BR', { weekday: 'short', day: 'numeric', month: 'short' });

  let text = $derived(show === 'clock' ? time.format(now) : show === 'timer' ? (live ? clock(left) : '') : show === 'stopwatch' ? (live ? clock(passed) : '') : (live?.text ?? ''));
  let sub = $derived(show === 'clock' ? date.format(now).replaceAll('.', '') : show === 'timer' ? (live?.on ? 'Terminou' : item.label) : live?.sub || item.label);
  let size = $derived(Math.min(h * (dial ? 0.25 : 0.36), (w * 1.5) / Math.max(4, text.length)));

  const ARC = 2 * Math.PI * 42 * 0.75;
</script>

{#if show === 'nowPlaying'}
  <div class="playing" class:wide class:off={live?.off}>
    {#if live?.art}
      {#await coverUrl(live.art) then src}<img {src} alt="" draggable="false" />{:catch}<Icon name="music" size={h * 0.32} />{/await}
    {:else}
      <span class="none"><Icon name="music" size={h * 0.32} /></span>
    {/if}
    <p style:font-size="{Math.max(12, Math.min(20, h * 0.16))}px"><b>{live?.text ?? ''}</b>{#if live?.sub}<span>{live.sub}</span>{/if}</p>
    {#if live && !live.off && !live.on}<i class="paused"><Icon name="pause" size={h * 0.24} /></i>{/if}
  </div>
{:else if show === 'analog'}
  {@const t = new Date(now)}
  <svg class="analog" viewBox="0 0 100 100" style="width:{Math.min(w, h) - 14}px" aria-hidden="true">
    <circle cx="50" cy="50" r="46" fill="var(--c)" />
    {#each { length: 12 } as _, i}<path d="M50 9v{i % 3 ? 3 : 6}" stroke="#fff" stroke-width="1.6" opacity=".75" transform="rotate({i * 30} 50 50)" />{/each}
    <g stroke="#fff" stroke-linecap="round">
      <path d="M50 50V28" stroke-width="4.5" transform="rotate({t.getHours() * 30 + t.getMinutes() / 2} 50 50)" />
      <path d="M50 50V16" stroke-width="3" transform="rotate({t.getMinutes() * 6} 50 50)" />
    </g>
    <circle cx="50" cy="50" r="3.4" fill="#fff" />
  </svg>
{:else}
  <div class="info" class:dial>
    {#if dial}
      <svg viewBox="0 0 100 100" style="width:{Math.min(w, h) - 16}px" aria-hidden="true">
        <g transform="rotate(135 50 50)" fill="none" stroke-width="6" stroke-linecap="round">
          <circle cx="50" cy="50" r="42" stroke="#34363b" stroke-dasharray="{ARC} 999" />
          <circle class="arc" cx="50" cy="50" r="42" stroke="var(--c)" stroke-dasharray="{ARC * value} 999" opacity={value > 0.004 ? 1 : 0} />
        </g>
      </svg>
    {/if}
    <b style:font-size="{size}px">{text}</b>
    {#if sub}<span style:font-size="{Math.max(11, Math.min(17, h * 0.12))}px">{sub}</span>{/if}
  </div>
{/if}

<style>
  .info { position: absolute; inset: 4px; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 4px; pointer-events: none; }
  svg { position: absolute; }
  .analog { inset: 0; margin: auto; }
  .arc { transition: stroke-dasharray 240ms ease-out; }
  b { color: var(--ink); font-family: 'Barlow Semi Condensed', sans-serif; font-weight: 600; line-height: 1; font-variant-numeric: tabular-nums; }
  span { max-width: 92%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--ink-soft); font-family: 'Barlow Semi Condensed', sans-serif; font-weight: 600; line-height: 1.1; }
  .dial span { max-width: 62%; }

  .playing { position: absolute; inset: 0; color: var(--c); pointer-events: none; }
  .playing img { position: absolute; width: 100%; height: 100%; object-fit: cover; }
  .none { position: absolute; inset: 0 0 26%; max-width: none; display: grid; place-items: center; color: var(--c); }
  .playing p { position: absolute; inset: auto 0 0; display: grid; gap: 2px; margin: 0; padding: 22px 8px 8px; background: linear-gradient(transparent, #0b0c0ee6 60%); }
  .playing b, .playing p span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; line-height: 1.15; }
  .playing p span { font-size: 0.85em; }
  .paused { position: absolute; inset: 0; display: grid; place-items: center; background: #0b0c0e80; color: #fff; }
  .off { opacity: 0.6; }

  .wide img, .wide .none, .wide .paused { inset: 0 auto 0 0; width: auto; height: 100%; aspect-ratio: 1; }
  .wide { display: flex; }
  .wide p { position: static; flex: 1; min-width: 0; align-content: center; padding: 8px 12px; background: none; }
  .wide img, .wide .none { position: relative; flex: none; }
</style>
