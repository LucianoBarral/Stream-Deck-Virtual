<script>
  import AppPicker from './AppPicker.svelte';
  import Icon from './Icon.svelte';
  import LevelPicker from './LevelPicker.svelte';
  import { api } from './lib/api.js';

  let { steps, pages, profiles, onchange } = $props();

  const groups = {
    'Apps e escrita': {
      open: ['Abrir app, arquivo ou site', () => ({ target: '', args: '' })],
      hotkey: ['Atalho de teclado', () => ({ keys: '' })],
      text: ['Digitar texto', () => ({ text: '' })],
      window: ['Janela ou programa', () => ({ op: 'focus', app: '' })],
      mouse: ['Mouse', () => ({ op: 'left' })],
    },
    'Som e mídia': {
      media: ['Controlar mídia', () => ({ command: 'playPause' })],
      volume: ['Mudar o volume', () => ({ op: 'toggleMute' })],
      mic: ['Microfone', () => ({ op: 'toggleMute' })],
      device: ['Trocar saída ou entrada de áudio', () => ({ id: '', name: '' })],
      sound: ['Tocar um som', () => ({ file: '', volume: 100 })],
      stopSounds: ['Parar todos os sons', () => ({})],
    },
    Sistema: {
      level: ['Ajustar um nível', () => ({ target: 'brightness', value: 50, relative: false })],
      system: ['Bloquear, suspender, desligar', () => ({ op: 'lock' })],
      web: ['Chamar um endereço da web', () => ({ url: '', method: 'GET', body: '' })],
      obs: ['Controlar o OBS', () => ({ op: 'scene', name: '' })],
    },
    Deck: {
      page: ['Ir para uma página', () => ({ page: pages[0].id })],
      back: ['Voltar uma página', () => ({})],
      profile: ['Trocar de perfil', () => ({ profile: profiles[0].id })],
      lockProfile: ['Travar a troca automática', () => ({})],
      delay: ['Pausa', () => ({ ms: 500 })],
    },
  };
  const types = Object.assign({}, ...Object.values(groups));
  const obsOps = {
    scene: 'Trocar de cena', record: 'Iniciar ou parar a gravação', pauseRecord: 'Pausar ou continuar a gravação', stream: 'Iniciar ou parar a transmissão',
    mute: 'Ligar ou desligar o mudo de uma fonte', source: 'Mostrar ou esconder uma fonte', virtualCam: 'Ligar ou desligar a câmera virtual',
    replay: 'Ligar ou desligar o buffer de replay', saveReplay: 'Salvar o replay', studio: 'Ligar ou desligar o modo estúdio', transition: 'Levar a prévia ao ar',
  };
  const obsNames = { scene: 'Escolha a cena', mute: 'Escolha a fonte', source: 'Escolha a fonte' };
  const systemOps = { lock: 'Bloquear o PC', screenOff: 'Apagar a tela', sleep: 'Suspender', signOut: 'Encerrar a sessão', restart: 'Reiniciar', shutDown: 'Desligar' };
  const windowOps = { focus: 'Trazer à frente', close: 'Fechar', minimize: 'Minimizar', maximize: 'Maximizar ou restaurar', pin: 'Deixar sempre visível, ou desfazer' };
  const mouseOps = { left: 'Clicar', double: 'Clique duplo', right: 'Botão direito', middle: 'Botão do meio', scrollUp: 'Rolar para cima', scrollDown: 'Rolar para baixo' };

  let devices = $state.raw([]);
  let usesDevices = $derived(steps.some((s) => s.do === 'device'));
  $effect(() => {
    if (usesDevices) api.soundDevices().then((d) => (devices = d), console.error);
  });

  /** Apps do menu Iniciar: a lista só é pedida quando o usuário abre. */
  let apps = $state.raw(null);
  let browsing = $state(-1);
  let find = $state('');
  async function browse(i) {
    [browsing, find] = [browsing === i ? -1 : i, ''];
    if (browsing >= 0) apps ??= await api.installedApps().catch(() => []);
  }
  let matches = $derived((apps ?? []).filter((a) => a.name.toLowerCase().includes(find.trim().toLowerCase())));
  const appName = (target) => apps?.find((a) => a.target === target)?.name ?? target.split('\\').at(-1).split('!')[0];

  let recording = $state(-1);

  let obs = $state.raw(null);
  let usesObs = $derived(steps.some((s) => s.do === 'obs'));
  $effect(() => {
    if (!usesObs) return;
    const load = async () => (obs = await api.obs());
    load();
    const stop = api.on('obs', load);
    return () => stop.then((s) => s());
  });

  const make = (type) => ({ do: type, ...types[type][1]() });
  const patch = (i, part, tag) => onchange(steps.map((s, n) => (n === i ? { ...s, ...part } : s)), tag && `${tag}-${i}`);
  const up = (i) => onchange(steps.map((s, n) => (n === i - 1 ? steps[i] : n === i ? steps[i - 1] : s)));

  const names = {
    Escape: 'Esc', ' ': 'Space', ArrowLeft: 'Left', ArrowRight: 'Right', ArrowUp: 'Up', ArrowDown: 'Down', ContextMenu: 'Menu',
    NumpadAdd: 'Num+', NumpadSubtract: 'Num-', NumpadMultiply: 'Num*', NumpadDivide: 'Num/',
  };
  function record(e, i) {
    if (recording !== i) return;
    e.preventDefault();
    e.stopPropagation();
    if (['Control', 'Shift', 'Alt', 'Meta', 'AltGraph'].includes(e.key)) return;
    // `code` dá a letra física, então Shift+2 grava "2" e não "@".
    const plain = e.code.match(/^(?:Key|Digit)(.)$/)?.[1] ?? e.code.match(/^Numpad(\d)$/)?.[0].replace('pad', '');
    const key = names[e.code] ?? plain ?? names[e.key] ?? e.key;
    const mods = [e.ctrlKey && 'Ctrl', e.shiftKey && 'Shift', e.altKey && 'Alt', e.metaKey && 'Win'].filter(Boolean);
    recording = -1;
    patch(i, { keys: [...mods, key].join('+') });
  }
</script>

{#each steps as step, i}
  <div class="step">
    <div class="row">
      <select aria-label="Tipo da ação" value={step.do} onchange={(e) => onchange(steps.map((s, n) => (n === i ? make(e.target.value) : s)))}>
        {#each Object.entries(groups) as [group, list]}<optgroup label={group}>{#each Object.entries(list) as [id, [name]]}<option value={id}>{name}</option>{/each}</optgroup>{/each}
      </select>
      {#if i > 0}<button class="btn quiet icon" onclick={() => up(i)} aria-label="Subir esta ação"><Icon name="chevron-up" size={16} /></button>{/if}
      <button class="btn quiet icon" onclick={() => onchange(steps.filter((_, n) => n !== i))} aria-label="Remover esta ação"><Icon name="x" size={16} /></button>
    </div>
    {#if step.do === 'open'}
      <div class="row">
        <input aria-label="O que abrir" placeholder="https://… ou caminho do programa" value={step.target} oninput={(e) => patch(i, { target: e.target.value }, 'target')} />
        <button class="btn" onclick={async () => { const target = await api.pickTarget(); if (target) patch(i, { target }); }}>Procurar</button>
      </div>
      <button class="btn" aria-expanded={browsing === i} onclick={() => browse(i)}><Icon name="layout-grid" size={16} /> {step.target.startsWith('shell:') ? appName(step.target) : 'Escolher app instalado'}</button>
      {#if browsing === i}
        <!-- svelte-ignore a11y_autofocus -->
        <input autofocus aria-label="Buscar app" placeholder="Buscar app…" bind:value={find} />
        <div class="apps">
          {#each matches as a (a.target)}
            <button onclick={() => { browsing = -1; patch(i, { target: a.target, args: '' }); }}>{a.name}</button>
          {:else}<p class="caption">{apps ? 'Nenhum app com esse nome.' : 'Procurando…'}</p>{/each}
        </div>
      {/if}
      <input aria-label="Argumentos" placeholder="Argumentos (opcional)" value={step.args} oninput={(e) => patch(i, { args: e.target.value }, 'args')} />
    {:else if step.do === 'hotkey'}
      <div class="row">
        <input aria-label="Atalho" placeholder={recording === i ? 'Aperte as teclas…' : 'Ctrl+Shift+S'} value={recording === i ? '' : step.keys}
          onkeydown={(e) => record(e, i)} onblur={() => (recording = -1)} oninput={(e) => patch(i, { keys: e.target.value }, 'keys')} />
        <button class="btn" onclick={(e) => { recording = i; e.currentTarget.previousElementSibling.focus(); }}>Gravar</button>
      </div>
    {:else if step.do === 'text'}
      <textarea aria-label="Texto" placeholder="Texto que será digitado" value={step.text} oninput={(e) => patch(i, { text: e.target.value }, 'text')}></textarea>
    {:else if step.do === 'media'}
      <select aria-label="Controle de mídia" value={step.command} onchange={(e) => patch(i, { command: e.target.value })}>
        <option value="playPause">Tocar ou pausar</option><option value="next">Próxima faixa</option>
        <option value="previous">Faixa anterior</option><option value="stop">Parar</option>
      </select>
    {:else if step.do === 'volume'}
      <select aria-label="Mudança de volume" value={step.op} onchange={(e) => patch(i, { op: e.target.value })}>
        <option value="toggleMute">Ligar ou desligar o mudo</option><option value="up">Aumentar 5%</option><option value="down">Diminuir 5%</option>
      </select>
      <AppPicker label="Volume de" empty="Windows (geral)" sounds value={step.app ?? ''} onpick={(app) => patch(i, { app: app || undefined })} />
    {:else if step.do === 'obs'}
      {@const names = { scene: obs?.scenes, mute: obs?.inputs, source: obs?.sources }[step.op]}
      <select aria-label="Ação no OBS" value={step.op} onchange={(e) => patch(i, { op: e.target.value, name: '' })}>
        {#each Object.entries(obsOps) as [id, name]}<option value={id}>{name}</option>{/each}
      </select>
      {#if obsNames[step.op]}
        <select aria-label={obsNames[step.op]} value={step.name} onchange={(e) => patch(i, { name: e.target.value })}>
          <option value="" disabled>{obsNames[step.op]}</option>
          {#if step.name && !names?.includes(step.name)}<option value={step.name}>{step.name}</option>{/if}
          {#each names ?? [] as n}<option value={n}>{n}</option>{/each}
        </select>
      {/if}
      {#if obs && !obs.connected}<p class="caption">{obs.problem ?? 'Conecte o OBS nas opções da página: clique fora das teclas.'}</p>{/if}
    {:else if step.do === 'mic'}
      <select aria-label="Microfone" value={step.op} onchange={(e) => patch(i, { op: e.target.value })}>
        <option value="toggleMute">Ligar ou desligar o mudo</option><option value="up">Aumentar 5%</option><option value="down">Diminuir 5%</option>
      </select>
    {:else if step.do === 'device'}
      <select aria-label="Aparelho de áudio" value={step.id} onchange={(e) => patch(i, { id: e.target.value, name: devices.find((d) => d.id === e.target.value)?.name ?? '' })}>
        <option value="">Próxima saída da lista</option>
        {#if step.id && !devices.some((d) => d.id === step.id)}<option value={step.id}>{step.name || 'Aparelho desligado'}</option>{/if}
        {#each [['Saídas', false], ['Microfones', true]] as [group, input]}
          <optgroup label={group}>{#each devices.filter((d) => d.input === input) as d}<option value={d.id}>{d.name}</option>{/each}</optgroup>
        {/each}
      </select>
    {:else if step.do === 'sound'}
      <div class="row">
        <input aria-label="Arquivo de som" placeholder="Arquivo mp3, wav, ogg…" value={step.file} oninput={(e) => patch(i, { file: e.target.value }, 'file')} />
        <button class="btn" onclick={async () => { const file = await api.pickTarget(true); if (file) patch(i, { file }); }}>Procurar</button>
      </div>
      <label class="row">Volume <input type="range" min="0" max="100" value={step.volume} oninput={(e) => patch(i, { volume: +e.target.value }, 'sound')} /> {step.volume}%</label>
      <p class="caption">Tocar de novo antes do fim para o som.</p>
    {:else if step.do === 'level'}
      <LevelPicker target={step.target} onpick={(target) => patch(i, { target })} />
      <div class="row">
        <select aria-label="Como ajustar" value={step.relative ? 'add' : 'set'} onchange={(e) => patch(i, { relative: e.target.value === 'add', value: e.target.value === 'add' ? step.value : Math.abs(step.value) })}>
          <option value="set">Colocar em</option><option value="add">Somar</option>
        </select>
        <input aria-label="Porcentagem" type="number" min={step.relative ? -100 : 0} max="100" value={step.value} onchange={(e) => patch(i, { value: Math.min(100, Math.max(step.relative ? -100 : 0, Math.round(+e.target.value || 0))) })} /> %
      </div>
    {:else if step.do === 'system'}
      <select aria-label="Ação do sistema" value={step.op} onchange={(e) => patch(i, { op: e.target.value })}>
        {#each Object.entries(systemOps) as [id, name]}<option value={id}>{name}</option>{/each}
      </select>
      {#if ['signOut', 'restart', 'shutDown'].includes(step.op)}<p class="caption">Acontece na hora. Prefira colocar em "Ao segurar".</p>{/if}
    {:else if step.do === 'window'}
      <select aria-label="Ação na janela" value={step.op} onchange={(e) => patch(i, { op: e.target.value })}>
        {#each Object.entries(windowOps) as [id, name]}<option value={id}>{name}</option>{/each}
      </select>
      <AppPicker label="Programa" empty="Janela em uso" value={step.app} onpick={(app) => patch(i, { app })} />
    {:else if step.do === 'mouse'}
      <select aria-label="Ação do mouse" value={step.op} onchange={(e) => patch(i, { op: e.target.value })}>
        {#each Object.entries(mouseOps) as [id, name]}<option value={id}>{name}</option>{/each}
      </select>
    {:else if step.do === 'web'}
      <div class="row">
        <select class="method" aria-label="Método" value={step.method} onchange={(e) => patch(i, { method: e.target.value })}><option>GET</option><option>POST</option><option>PUT</option></select>
        <input aria-label="Endereço" placeholder="https://…" value={step.url} onchange={(e) => { const url = e.target.value.trim(); patch(i, { url: !url || /^https?:/i.test(url) ? url : `https://${url}` }); }} />
      </div>
      {#if step.method !== 'GET'}<textarea aria-label="Conteúdo" placeholder="Conteúdo enviado (opcional)" value={step.body} oninput={(e) => patch(i, { body: e.target.value }, 'body')}></textarea>{/if}
    {:else if step.do === 'page'}
      <select aria-label="Página" value={step.page} onchange={(e) => patch(i, { page: e.target.value })}>
        {#each pages as p}<option value={p.id}>{p.name}</option>{/each}
      </select>
    {:else if step.do === 'profile'}
      <select aria-label="Perfil" value={step.profile} onchange={(e) => patch(i, { profile: e.target.value })}>
        {#each profiles as p}<option value={p.id}>{p.name}</option>{/each}
      </select>
    {:else if step.do === 'delay'}
      <label class="row"><input type="number" min="0" max="60000" step="50" value={step.ms} onchange={(e) => patch(i, { ms: Math.min(60000, Math.max(0, Math.round(+e.target.value || 0))) })} /> milissegundos</label>
    {/if}
  </div>
{/each}
<button class="btn quiet add" onclick={() => onchange([...steps, make(steps.length ? 'delay' : 'open')])}><Icon name="plus" size={16} /> {steps.length ? 'Adicionar outra ação' : 'Adicionar ação'}</button>

<style>
  .step { display: grid; gap: 6px; padding: 8px; border-radius: 10px; background: var(--case); }
  .row { display: flex; gap: 6px; align-items: center; }
  p { margin: 0; }
  .add { justify-self: start; }
  .method { width: 84px; flex: none; }
  .apps { display: grid; max-height: 220px; overflow-y: auto; border-radius: 8px; background: var(--well); }
  .apps button { min-height: 32px; padding: 6px 10px; border: 0; background: none; text-align: left; }
  .apps button:hover { background: var(--cap); }
  .apps p { padding: 10px; }
</style>
