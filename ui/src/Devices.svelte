<script>
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';
  import { api } from './lib/api.js';

  let { onmessage } = $props();
  let devices = $state.raw([]);
  let invite = $state.raw(null);
  let confirming = $state(null);

  async function refresh() {
    const next = await api.devices();
    // O convite some quando é usado, expira ou recebe códigos errados demais.
    if (invite && !next.inviting) {
      const added = next.devices.find((d) => !devices.some((o) => o.id === d.id));
      onmessage(added ? `${added.name} conectado.` : 'O código venceu. Gere outro para conectar.', !added);
      invite = null;
    }
    devices = next.devices;
  }
  const attempt = (fn) => async () => {
    try { await fn(); } catch (e) { onmessage(String(e), true); }
  };
  const start = attempt(async () => (invite = await api.invite()));
  const cancel = attempt(async () => { invite = null; await api.cancelInvite(); });
  const remove = (id) => attempt(async () => { confirming = null; await api.revoke(id); })();

  onMount(() => {
    refresh();
    const stop = api.on('devices', refresh);
    return () => {
      stop.then((s) => s());
      if (invite) api.cancelInvite();
    };
  });
</script>

<h2>Celulares e tablets</h2>
{#each devices as d (d.id)}
  <div class="device">
    <span class="name">{d.name}<small class:on={d.online}>{d.online ? 'Conectado' : 'Desconectado'}</small></span>
    {#if confirming === d.id}
      <button class="btn danger" onclick={() => remove(d.id)}>Remover</button>
      <button class="btn quiet" onclick={() => (confirming = null)}>Manter</button>
    {:else}
      <button class="btn quiet icon" aria-label="Remover {d.name}" onclick={() => (confirming = d.id)}><Icon name="trash-2" size={16} /></button>
    {/if}
  </div>
{/each}
<button class="btn" onclick={start}><Icon name="plus" size={16} /> Conectar aparelho</button>

<svelte:window onkeydown={(e) => invite && e.key === 'Escape' && cancel()} />
{#if invite}
  <div class="veil">
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="pair-title">
      <h2 id="pair-title">Conectar aparelho</h2>
      <p>Abra o app no celular ou tablet, na mesma rede deste PC, e leia o código.</p>
      <img src="data:image/svg+xml;utf8,{encodeURIComponent(invite.svg)}" alt="QR code de conexão" width="260" height="260" />
      <p class="caption">Sem câmera? Digite no aparelho:</p>
      <code>{invite.text.match(/.{1,5}/g).join(' ')}</code>
      <p class="caption">Vale por 2 minutos e para um aparelho. Se o Windows perguntar, permita o acesso à rede.</p>
      <!-- svelte-ignore a11y_autofocus -->
      <button class="btn" autofocus onclick={cancel}>Cancelar</button>
    </div>
  </div>
{/if}

<style>
  h2 { margin: 10px 0 0; font-size: 15px; font-weight: 600; }
  .device { display: flex; align-items: center; gap: 6px; }
  .name { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  small { display: block; color: var(--ink-soft); font-size: 13px; }
  small.on { color: var(--ok); }
  .veil { position: fixed; inset: 0; z-index: 5; display: grid; place-items: center; background: #0009; }
  .dialog { display: grid; justify-items: center; gap: 12px; width: 380px; padding: 22px; border: 1px solid var(--line); border-radius: 16px; background: var(--case-high); text-align: center; }
  .dialog h2, .dialog p { margin: 0; }
  img { border-radius: 12px; background: #fff; }
  code { font: 600 15px/1.5 Consolas, monospace; user-select: text; }
</style>
