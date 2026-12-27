<script>
  import { onMount } from 'svelte';
  import { api } from './lib/api.js';

  let { onmessage } = $props();
  let info = $state.raw(null);
  let port = $state(4455);
  let password = $state('');
  let editing = $state(false);

  async function refresh() {
    info = await api.obs();
    if (!editing) port = info.port;
  }
  async function apply(enabled) {
    try {
      // Campo vazio mantém a senha já guardada.
      await api.setObs(enabled, Math.round(+port) || 4455, password || null);
      password = '';
      editing = false;
      await refresh();
    } catch (e) {
      onmessage(String(e), true);
    }
  }
  onMount(() => {
    refresh();
    const stop = api.on('obs', refresh);
    return () => stop.then((s) => s());
  });
</script>

<h2>OBS</h2>
{#if info}
  {#if info.enabled}
    <p class:on={info.connected} class:bad={info.problem} role="status">{info.connected ? `Conectado, com ${info.scenes.length} cenas` : (info.problem ?? 'Conectando…')}</p>
  {/if}
  {#if info.enabled && !editing}
    <div class="row">
      <button class="btn" onclick={() => (editing = true)}>Mudar a conexão</button>
      <button class="btn quiet" onclick={() => apply(false)}>Desligar</button>
    </div>
  {:else}
    <p class="caption">No OBS, abra Ferramentas, Configurações do servidor WebSocket, e marque Ativar servidor WebSocket. A senha está no mesmo lugar, em Mostrar informações de conexão.</p>
    <form onsubmit={(e) => { e.preventDefault(); apply(true); }}>
      <label class="field"><span>Senha</span>
        <input type="password" autocomplete="off" placeholder={info.hasPassword ? 'Já guardada no Windows' : ''} bind:value={password} />
      </label>
      <label class="field"><span>Porta</span><input type="number" min="1" max="65535" bind:value={port} /></label>
      <div class="row">
        <button class="btn">Conectar ao OBS</button>
        {#if editing}<button type="button" class="btn quiet" onclick={() => (editing = false)}>Cancelar</button>{/if}
      </div>
    </form>
  {/if}
{/if}

<style>
  h2 { margin: 10px 0 0; font-size: 15px; font-weight: 600; }
  p { margin: 0; }
  .on { color: var(--ok); }
  .bad { color: var(--fail); }
  form { display: grid; gap: 10px; }
  .row { display: flex; gap: 6px; }
</style>
