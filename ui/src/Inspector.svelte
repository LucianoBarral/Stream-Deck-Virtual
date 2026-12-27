<script>
  import AppPicker from './AppPicker.svelte';
  import Icon from './Icon.svelte';
  import Steps from './Steps.svelte';
  import { storeAppIcon, storeImage } from './lib/api.js';
  import { MAX_ICONS, hasState, iconsOf, setIcons } from './lib/grid.js';
  import { choices } from './lib/icons.js';
  import { levelName } from './lib/levels.js';
  import { colors as named } from './lib/presets.js';
  import LevelPicker from './LevelPicker.svelte';

  /** `fixed` é um knob da faixa, que não tem posição nem outro formato. */
  let { item, fixed = false, profile, profiles, onchange, onremove, onduplicate, ontest, onopen, onerror } = $props();

  const widgets = { clock: ['Relógio', ''], timer: ['Timer', 'Timer'], nowPlaying: ['O que está tocando', ''], analog: ['Relógio de ponteiros', ''], stopwatch: ['Cronômetro', 'Cronômetro'], counter: ['Contador', 'Contador'], cpu: ['Uso da CPU', 'CPU'], gpu: ['Uso da placa de vídeo', 'GPU'], ram: ['Memória em uso', 'Memória'], net: ['Velocidade da internet', 'Internet'], disk: ['Espaço no disco C', 'Disco'], battery: ['Bateria', 'Bateria'] };
  const hints = {
    clock: 'Mostra também a data.', cpu: 'Atualiza a cada segundo, só enquanto aparece na tela.', ram: 'Atualiza a cada segundo, só enquanto aparece na tela.',
    gpu: 'Uso de 3D, como no Gerenciador de Tarefas. Atualiza só enquanto aparece na tela.', net: 'Mostra o que chega e o que sai por segundo.', disk: 'Mostra quanto está ocupado e quanto sobra.', battery: 'Só em notebooks.',
    stopwatch: 'Toque para iniciar ou parar. Segure para zerar.', counter: 'Cada toque soma um. Segure para zerar. O número fica guardado.',
    timer: 'Toque para iniciar ou pausar. Segure para zerar. Avisa com um som no PC.',
    nowPlaying: 'Toque para pausar ou continuar. Com duas ou mais colunas, a capa fica ao lado do texto.',
  };
  /** O nome acompanha o tipo enquanto for um dos nomes prontos. */
  function setWidget(show) {
    onchange((i) => {
      if (Object.values(widgets).some(([, name]) => name === i.label)) i.label = widgets[show][1];
      i.kind.show = show;
    });
  }

  const colors = Object.values(named);
  let search = $state('');
  let found = $derived(Object.keys(choices).filter((n) => n.includes(search.trim().toLowerCase())));
  let folderPage = $derived(profile.pages.find((p) => p.id === item.kind.page));

  /** Lugar que a lista de ícones preenche. Igual ao total, acrescenta mais um. `on` é o ícone da tecla ativa. */
  let slot = $state(0);
  let mine = $derived(iconsOf(item));
  let reacts = $derived(hasState(item));
  let playKey = $derived(item.kind.tap?.some((s) => s.do === 'media' && s.command === 'playPause'));
  function putIcon(name) {
    if (slot === 'on') return onchange((i) => (i.iconOn = name));
    const next = [...mine];
    next[slot] = name;
    onchange((i) => setIcons(i, next));
  }
  function dropIcon(n) {
    onchange((i) => setIcons(i, mine.filter((_, k) => k !== n)));
    slot = Math.max(0, Math.min(+slot || 0, mine.length - 2));
  }

  let program = $derived(item.kind.tap?.find((s) => s.do === 'open')?.target);
  async function programIcon() {
    try {
      const hash = await storeAppIcon(program);
      putIcon(`img:${hash}`);
    } catch (e) {
      onerror(String(e));
    }
  }

  async function upload(e) {
    const file = e.target.files[0];
    e.target.value = '';
    if (!file) return;
    try {
      const hash = await storeImage(file);
      putIcon(`img:${hash}`);
    } catch {
      onerror('Não foi possível ler esta imagem. Use PNG, JPG ou WebP.');
    }
  }
</script>

<label class="field"><span>Nome</span>
  <input value={item.label} maxlength="60" oninput={(e) => onchange((i) => (i.label = e.target.value), 'label')} />
</label>

{#if item.kind.type === 'button'}
  <section>
    <h3>Ao tocar</h3>
    <Steps steps={item.kind.tap} pages={profile.pages} {profiles} onchange={(s, tag) => onchange((i) => (i.kind.tap = s), tag && `tap-${tag}`)} />
  </section>
  <section>
    <h3>No segundo toque</h3>
    {#if !item.kind.alt?.length}<p class="caption">Opcional. Com ações aqui, os toques alternam entre as duas listas, e a tecla fica acesa no segundo estado.</p>{/if}
    <Steps steps={item.kind.alt ?? []} pages={profile.pages} {profiles} onchange={(s, tag) => onchange((i) => (i.kind.alt = s), tag && `alt-${tag}`)} />
  </section>
  <section>
    <h3>Ao segurar</h3>
    <Steps steps={item.kind.hold} pages={profile.pages} {profiles} onchange={(s, tag) => onchange((i) => (i.kind.hold = s), tag && `hold-${tag}`)} />
  </section>
{:else if item.kind.type === 'folder'}
  <label class="field"><span>Página que a pasta abre</span>
    <select value={item.kind.page} onchange={(e) => onchange((i) => (i.kind.page = e.target.value))}>
      {#each profile.pages as p}<option value={p.id}>{p.name}</option>{/each}
    </select>
  </label>
  <button class="btn" onclick={() => onopen(item.kind.page)}>Editar a página {folderPage?.name}</button>
{:else if item.kind.type === 'widget'}
  <label class="field"><span>O que mostrar</span>
    <select value={item.kind.show} onchange={(e) => setWidget(e.target.value)}>
      {#each Object.entries(widgets) as [id, [name]]}<option value={id}>{name}</option>{/each}
    </select>
  </label>
  {#if item.kind.show === 'timer'}
    <label class="field"><span>Duração em minutos</span>
      <input type="number" min="1" max="1440" value={item.kind.minutes} onchange={(e) => { const n = Math.min(1440, Math.max(1, Math.round(+e.target.value || 1))); onchange((i) => (i.kind.minutes = n)); e.target.value = n; }} />
    </label>
  {/if}
  <p class="caption">{hints[item.kind.show]}</p>
{:else}
  <div class="field"><span>O que controlar</span>
    <LevelPicker target={item.kind.target} onpick={(target) => onchange((i) => {
      if (i.label === levelName(i.kind.target)) i.label = levelName(target);
      i.kind.target = target;
    })} />
  </div>
  {#if !fixed}
    <label class="field"><span>Formato do controle</span>
      <select value={item.kind.type} onchange={(e) => onchange((i) => (i.kind.type = e.target.value))}>
        <option value="slider">Slider</option><option value="knob">Knob</option>
      </select>
    </label>
  {/if}
  <p class="caption">{item.kind.target === 'brightness' ? 'Funciona em monitores com DDC/CI ligado. Se aparecer "Travado", desligue o modo jogo, eco ou contraste dinâmico no menu do monitor. A tela de notebooks não aceita.' : 'Aperte o knob sem girar para ligar ou desligar o mudo.'}{fixed ? ' Na barra, arraste para os lados para mudar a ordem.' : ''}</p>
  {#if item.kind.target.app}<p class="caption">Funciona enquanto o programa estiver tocando som na saída padrão.</p>{/if}
{/if}

<section>
  <h3>Cor</h3>
  <div class="colors">
    {#each colors as c}
      <button class="swatch" class:on={item.color === c} style:background={c} aria-label="Cor {c}" aria-pressed={item.color === c} onclick={() => onchange((i) => (i.color = c))}></button>
    {/each}
    <input type="color" aria-label="Outra cor" value={item.color} oninput={(e) => onchange((i) => (i.color = e.target.value), 'color')} />
  </div>
</section>

{#if item.kind.type !== 'widget'}
<section>
  <h3>Ícones</h3>
  <div class="mine">
    {#each mine as name, n}
      <span class="chosen" class:on={slot === n}>
        <button aria-label="Trocar o ícone {n + 1}" aria-pressed={slot === n} onclick={() => (slot = n)}><Icon {name} size={24} /></button>
        <button class="drop" aria-label="Tirar o ícone {n + 1}" title="Tirar" onclick={() => dropIcon(n)}><Icon name="x" size={12} /></button>
      </span>
    {/each}
    {#if mine.length < MAX_ICONS}
      <button class="more" class:on={slot === mine.length} aria-pressed={slot === mine.length} onclick={() => (slot = mine.length)}><Icon name="plus" size={18} /></button>
    {/if}
  </div>
  {#if reacts}
    <div class="mine active">
      <span class="chosen" class:on={slot === 'on'}>
        <button aria-label="Ícone da tecla ativa" aria-pressed={slot === 'on'} onclick={() => (slot = slot === 'on' ? 0 : 'on')}>
          {#if item.iconOn}<Icon name={item.iconOn} size={24} />{:else}<small>Auto</small>{/if}
        </button>
        {#if item.iconOn}<button class="drop" aria-label="Voltar para o automático" title="Voltar para o automático" onclick={() => onchange((i) => (i.iconOn = ''))}><Icon name="x" size={12} /></button>{/if}
      </span>
      <p class="caption"><strong>{item.kind.alt?.length ? 'No segundo estado' : playKey ? 'Enquanto toca' : item.kind.tap?.some((s) => s.do === 'obs' || s.do === 'device' || s.do === 'lockProfile') ? 'Enquanto ativa' : 'No mudo'}</strong>
        {item.iconOn ? 'Este ícone entra no lugar do primeiro.' : 'Microfone, som, tocar e OBS trocam sozinhos. Clique para escolher outro.'}</p>
    </div>
  {/if}
  <p class="caption">{slot === 'on' ? 'Escolha abaixo o ícone da tecla ativa.' : slot < mine.length ? 'Escolha abaixo o que entra no lugar do ícone marcado.' : 'Escolha abaixo o ícone que será acrescentado.'} Cabem até {MAX_ICONS} na mesma tecla.</p>
  <div class="row">
    <input aria-label="Buscar ícone" placeholder="Em inglês: play, mic…" bind:value={search} />
    {#if program}<button class="btn" onclick={programIcon} title="Usar o ícone do programa"><Icon name="app-window" size={16} /> Do app</button>{/if}
    <label class="btn"><Icon name="upload" size={16} /> Imagem<input type="file" accept="image/png,image/jpeg,image/webp" onchange={upload} /></label>
  </div>
  <div class="icons">
    {#each found as name (name)}
      <button class:on={slot === 'on' ? item.iconOn === name : mine.includes(name)} aria-label={name} title={name} onclick={() => putIcon(name)}><Icon {name} /></button>
    {/each}
  </div>
</section>
{/if}

<footer>
  {#if item.kind.type === 'button'}<button class="btn" onclick={ontest} disabled={!item.kind.tap.length}>Testar</button>{/if}
  {#if !fixed}<button class="btn" onclick={onduplicate}>Duplicar</button>{/if}
  <button class="btn danger" onclick={onremove}>Excluir</button>
</footer>

<style>
  section { display: grid; gap: 8px; }
  h3 { margin: 0; font-size: 14px; font-weight: 600; }
  p { margin: 0; }
  .row { display: flex; gap: 6px; }
  .colors { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .swatch { width: 26px; height: 26px; padding: 0; border: 1px solid #ffffff2e; border-radius: 8px; }
  .swatch.on { outline: 2px solid var(--ink); outline-offset: 2px; }
  input[type='color'] { width: 34px; height: 28px; padding: 0; border: 1px solid var(--line); border-radius: 8px; background: none; }
  input[type='file'] { position: absolute; width: 1px; height: 1px; opacity: 0; }
  .icons { display: grid; grid-template-columns: repeat(auto-fill, minmax(34px, 1fr)); gap: 4px; max-height: 154px; overflow-y: auto; padding: 4px; border-radius: 10px; background: var(--well); }
  .icons button { display: grid; place-items: center; height: 34px; padding: 0; border: 0; border-radius: 7px; background: none; color: var(--ink-soft); }
  .icons button:hover { background: var(--cap); color: var(--ink); }
  .icons .on { background: var(--cap-high); color: var(--signal); }
  .mine { display: flex; flex-wrap: wrap; gap: 10px; }
  .active { flex-wrap: nowrap; align-items: center; }
  .active .caption { flex: 1; }
  .active strong { display: block; color: var(--ink); }
  .chosen { position: relative; }
  .chosen > button:first-child, .more { display: grid; place-items: center; width: 48px; height: 48px; padding: 0; border: 1px solid var(--line); border-radius: 11px; background: var(--cap); color: var(--ink); }
  .more { border-style: dashed; background: none; color: var(--ink-soft); }
  .chosen.on > button:first-child, .more.on { outline: 2px solid var(--ink); outline-offset: 1px; }
  .chosen .drop { position: absolute; top: -7px; right: -7px; display: grid; place-items: center; width: 22px; height: 22px; padding: 0; border: 2px solid var(--case-high); border-radius: 50%; background: var(--cap-high); color: var(--ink); }
  .chosen .drop:hover { background: var(--fail); }
  footer { display: flex; gap: 6px; }
</style>
