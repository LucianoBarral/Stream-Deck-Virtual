<script>
  import { imageUrl } from './lib/api.js';
  import { icons } from './lib/icons.js';

  let { name, size = 18 } = $props();
  let nodes = $derived(icons[name]);
</script>

{#if name?.startsWith('img:')}
  {#await imageUrl(name.slice(4)) then src}
    <img {src} alt="" draggable="false" style:width="{size}px" style:height="{size}px" />
  {:catch}
    <span class="missing">Imagem ausente</span>
  {/await}
{:else if nodes}
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    {#each nodes as [tag, attrs]}
      <svelte:element this={tag} xmlns="http://www.w3.org/2000/svg" {...attrs} />
    {/each}
  </svg>
{/if}

<style>
  svg, img { display: block; flex: none; }
  img { border-radius: 18%; object-fit: cover; }
  .missing { font-size: 11px; }
</style>
