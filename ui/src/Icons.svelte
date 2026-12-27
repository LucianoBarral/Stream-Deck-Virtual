<script>
  import { backOut } from 'svelte/easing';
  import Icon from './Icon.svelte';
  import { iconsOf } from './lib/grid.js';

  /** Os ícones de uma tecla de `side` pixels. Até três ficam lado a lado; quatro, em duas linhas, ou em uma só nas teclas largas. */
  let { item, side, wide = false, now = null } = $props();
  let list = $derived(iconsOf(item, now));
  const calm = matchMedia('(prefers-reduced-motion: reduce)');
  /** O ícone novo salta para o lugar. Só roda na troca, não ao abrir a página. */
  const pop = () => ({ duration: calm.matches ? 0 : 240, easing: backOut, css: (t) => `transform:scale(${0.4 + 0.6 * t}); opacity:${Math.min(1, t * 2)}` });
  let rows = $derived(list.length > 3 && !wide ? 2 : 1);
  let share = $derived(list.length < 2 ? 0.4 : wide ? 0.34 : list.length > 2 ? 0.21 : 0.31);
  const size = (name) => Math.round(side * share * (name.startsWith('img:') ? (list.length < 2 ? 1.35 : 1.12) : 1));
</script>

{#if list.length < 2}
  {#key list[0]}<span class="one" in:pop><Icon name={list[0]} size={size(list[0] ?? '')} /></span>{/key}
{:else}
  <span class="set" style="grid-template-columns:repeat({Math.ceil(list.length / rows)}, auto); gap:{Math.round(side * 0.05)}px">
    {#each list as name}{#key name}<span class="one" in:pop><Icon {name} size={size(name)} /></span>{/key}{/each}
  </span>
{/if}

<style>
  .one { display: block; }
  .set { display: grid; place-items: center; }
</style>
