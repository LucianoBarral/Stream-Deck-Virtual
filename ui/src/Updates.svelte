<script>
  import Icon from './Icon.svelte';
  import { api } from './lib/api.js';

  let { info, onmessage } = $props();
  let busy = $state(false);

  async function check() {
    busy = true;
    try {
      const now = await api.checkUpdate();
      if (!now.ready) onmessage(now.installed ? `Você já tem a versão mais nova, a ${now.version}.` : 'Esta cópia não foi instalada, então não se atualiza.');
    } catch (e) { onmessage(String(e), true); }
    busy = false;
  }
</script>

<h2>Atualizações</h2>
<p class="caption">
  {#if info?.ready}A versão {info.ready} está pronta. Ela entra sozinha quando você fechar esta janela e o deck ficar parado.
  {:else}Versão {info?.version ?? '…'}. O app procura versões novas sozinho e instala quando você não está usando.{/if}
</p>
{#if !info?.ready}<button class="btn" disabled={busy} onclick={check}><Icon name="refresh-cw" size={15} /> {busy ? 'Procurando…' : 'Procurar agora'}</button>{/if}

<style>
  h2 { margin: 10px 0 0; font-size: 15px; font-weight: 600; }
  p { margin: 0; }
</style>
