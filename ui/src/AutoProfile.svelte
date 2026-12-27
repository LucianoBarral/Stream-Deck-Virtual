<script>
  import AppPicker from './AppPicker.svelte';
  import Icon from './Icon.svelte';

  let { apps, locked, onapps, onlock } = $props();
</script>

<h2>Troca automática</h2>
<p class="caption">Ative este perfil sozinho quando um destes programas estiver em uso. Ao sair dele, o deck volta ao perfil anterior.</p>
{#each apps as app (app)}
  <div class="app"><span>{app.replace(/\.exe$/, '')}</span>
    <button class="btn quiet icon" aria-label="Remover {app}" onclick={() => onapps(apps.filter((a) => a !== app))}><Icon name="x" size={14} /></button>
  </div>
{/each}
<AppPicker label="Adicionar programa" empty="Adicionar programa…" value="" hide={apps} onpick={(app) => app && onapps([...apps, app])} />
{#if apps.length}<p class="caption">Com esta janela aberta, a troca fica em pausa.</p>{/if}
<label class="lock"><input type="checkbox" checked={locked} onchange={(e) => onlock(e.target.checked)} /> Travar o perfil atual</label>

<style>
  h2 { margin: 10px 0 0; font-size: 15px; font-weight: 600; }
  p { margin: 0; }
  .app { display: flex; align-items: center; min-height: 34px; padding-left: 10px; border-radius: 8px; background: var(--cap); }
  .app span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .lock input { width: 18px; height: 18px; margin: 0; accent-color: var(--signal); }
  .lock { display: flex; align-items: center; gap: 8px; }
</style>
