<script>
  import Icon from './Icon.svelte';
  import { ink } from './lib/grid.js';
  import { presets } from './lib/presets.js';

  /** Galeria de teclas prontas. `ongrab` começa a arrastar e `onadd` coloca no primeiro espaço livre. */
  let { ongrab, onadd } = $props();
  let search = $state('');
  let opened = $state(presets[0][0]);

  const plain = (s) => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
  const names = { clock: 'Relógio', analog: 'Relógio de ponteiros' };
  const title = (p) => p.label || names[p.kind.show];
  let query = $derived(plain(search.trim()));
  let groups = $derived(
    query ? [['Encontradas', presets.flatMap(([, list]) => list).filter((p) => plain(title(p)).includes(query))]] : presets,
  );
</script>

<input aria-label="Buscar tecla pronta" placeholder="Buscar: mudo, gravar…" bind:value={search} />
{#each groups as [name, list] (name)}
  {@const open = query || opened === name}
  <section>
    {#if !query}
      <button class="group" aria-expanded={open} onclick={() => (opened = open ? null : name)}>{name}<small>{list.length}</small></button>
    {/if}
    {#if open}
      <div class="list">
        {#each list as p}
          <button class="preset" onpointerdown={(e) => ongrab(e, p)} onkeydown={(e) => e.key === 'Enter' && onadd(p)}>
            <span class="mini" class:dark={p.kind.type !== 'button'} style="--c:{p.color}; --on:{ink(p.color)}"><Icon name={p.icon} size={19} /></span>
            <span>{title(p)}{p.kind.type === 'slider' ? ' (slider)' : ''}</span>
          </button>
        {:else}<p>Nenhuma tecla com esse nome.</p>{/each}
      </div>
    {/if}
  </section>
{/each}

<style>
  section { display: grid; gap: 6px; }
  .group { display: flex; justify-content: space-between; min-height: 32px; padding: 6px 10px; border: 0; border-radius: 8px; background: none; color: var(--ink-soft); text-align: left; }
  .group:hover, .group[aria-expanded='true'] { background: var(--cap); color: var(--ink); }
  .list { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 8px 4px; padding-bottom: 6px; }
  .preset { display: grid; justify-items: center; align-content: start; gap: 5px; padding: 4px 0; border: 0; border-radius: 10px; background: none; color: var(--ink-soft); font: 600 12px/1.1 'Barlow Semi Condensed', sans-serif; overflow-wrap: anywhere; cursor: grab; touch-action: none; }
  .preset:hover { color: var(--ink); }
  .mini { display: grid; place-items: center; width: 46px; height: 46px; border-radius: 11px; background: linear-gradient(165deg, color-mix(in srgb, var(--c) 86%, #fff), var(--c) 45%, color-mix(in srgb, var(--c) 80%, #000)); box-shadow: inset 0 0 0 1px #ffffff30, 0 0 0 2px #050506, 0 0 0 3px #2f2f33; color: var(--on); }
  .mini.dark { background: #0d0e10; color: var(--c); }
  p { grid-column: 1 / -1; margin: 0; color: var(--ink-soft); }
</style>
