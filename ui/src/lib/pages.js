/** Páginas prontas do editor, e a conta de como se sai de uma página. */
import { firstFree } from './grid.js';
import { colors as c, guarded, key, keys, light, media, mouse, obs, open, slider, system, volume, widget, windowOp } from './presets.js';

export const backKey = () => key('Voltar', 'arrow-left', c.preto, { do: 'back' });

/** Dá para sair pelas teclas: há um Voltar, ou elas levam ao início. Mesma conta de `has_exit` em model.rs. */
export function hasExit(profile, id) {
  const items = (p) => profile.pages.find((x) => x.id === p)?.items ?? [];
  const steps = (i) => (i.kind.type === 'button' ? [...i.kind.tap, ...i.kind.hold, ...(i.kind.alt ?? [])] : []);
  if (items(id).flatMap(steps).some((s) => s.do === 'back')) return true;
  const seen = new Set(), next = [id];
  while (next.length) {
    const at = next.pop();
    if (at === profile.home) return true;
    if (seen.has(at)) continue;
    seen.add(at);
    for (const i of items(at)) next.push(...(i.kind.type === 'folder' ? [i.kind.page] : steps(i).filter((s) => s.do === 'page').map((s) => s.page)));
  }
  return false;
}

/** O atalho só vale dentro do programa, então a janela dele vem para a frente antes. */
const inside = (app) => (label, icon, color, combo) =>
  key(label, icon, color, { do: 'window', op: 'focus', app }, { do: 'delay', ms: 120 }, keys(combo));
const spotify = inside('spotify.exe');
const discord = inside('discord.exe');
/** O programa não conta o estado, então o ícone alterna a cada toque. Segurar manda o atalho sem trocar o ícone, para acertar os dois. */
const toggled = (item, iconOn) => ({ ...item, iconOn, kind: { ...item.kind, alt: item.kind.tap, hold: item.kind.tap } });
const muteApp = (label, color, app) => key(label, 'volume-x', color, { do: 'volume', op: 'toggleMute', app });
const at = (x, y, w, h, item) => ({ ...item, x, y, w, h });
const verde = '#1db954', blurple = '#5865f2';

/** Apps comuns, na ordem em que entram na página. O nome é o do menu Iniciar. */
const common = [
  [/^google chrome$/i, c.amarelo], [/^microsoft edge$/i, c.ceu], [/^firefox$/i, c.laranja], [/^brave$/i, c.laranja], [/^opera( gx)?( browser| stable)?$/i, c.vermelho],
  [/^whatsapp$/i, c.verde], [/^telegram( desktop)?$/i, c.ceu], [/^discord$/i, blurple], [/^spotify$/i, verde], [/^steam$/i, c.azul],
  [/^epic games launcher$/i, c.preto], [/^riot client$/i, c.vermelho], [/^obs studio/i, c.preto], [/^visual studio code$/i, c.azul], [/^(capcut|davinci resolve.*|adobe premiere pro.*)$/i, c.roxo],
  [/^(adobe )?photoshop.*$/i, c.azul], [/^word( \d+)?$/i, c.azul], [/^excel( \d+)?$/i, c.verde], [/^powerpoint( \d+)?$/i, c.laranja], [/^microsoft teams.*$/i, c.roxo],
  [/^(explorador de arquivos|file explorer)$/i, c.amarelo], [/^(bloco de notas|notepad)$/i, c.ceu], [/^(calculadora|calculator)$/i, c.roxo],
  [/^(fotos|photos|microsoft fotos)$/i, c.ceu], [/^(ferramenta de captura|snipping tool)$/i, c.rosa], [/^(terminal|windows terminal)$/i, c.preto],
];

/**
 * `app` acha o programa entre os instalados, para abrir e usar o ícone dele.
 * `make` recebe a tecla de abrir, os apps instalados e o que o OBS tem. Teclas sem posição ocupam os espaços livres em ordem.
 */
export const readyPages = [
  {
    name: 'Spotify', icon: 'music', color: verde, cols: 6, rows: 3, app: /^spotify$/i, link: 'spotify:', hint: 'Música, volume e busca',
    make: ({ launch }) => [
      at(1, 0, 3, 1, widget('Tocando agora', 'music', 'nowPlaying', verde)), at(4, 0, 1, 1, launch),
      at(5, 0, 1, 3, slider('Spotify', 'volume-2', verde, { app: 'spotify.exe' })),
      key('Anterior', 'skip-back', verde, media('previous')), key('Tocar e pausar', 'play', verde, media('playPause')), key('Próxima', 'skip-forward', verde, media('next')),
      spotify('Aleatório', 'shuffle', c.preto, 'Ctrl+S'), spotify('Repetir', 'repeat', c.preto, 'Ctrl+R'),
      spotify('Curtir', 'heart', c.rosa, 'Alt+Shift+B'), spotify('Buscar', 'search', c.preto, 'Ctrl+L'), spotify('Biblioteca', 'list-music', c.preto, 'Alt+Shift+0'),
      spotify('Início', 'house', c.preto, 'Alt+Shift+H'), muteApp('Mudo do Spotify', c.azul, 'spotify.exe'),
    ],
  },
  {
    name: 'Discord', icon: 'headphones', color: blurple, cols: 5, rows: 3, app: /^discord$/i, link: 'discord://', hint: 'Voz, canais e volume',
    make: ({ launch }) => [
      at(4, 0, 1, 3, slider('Discord', 'volume-2', blurple, { app: 'discord.exe' })),
      launch, toggled(discord('Mudo', 'mic', c.vermelho, 'Ctrl+Shift+M'), 'mic-off'), toggled(discord('Ensurdecer', 'headphones', c.vermelho, 'Ctrl+Shift+D'), 'headphone-off'),
      discord('Atender', 'phone', c.verde, 'Ctrl+Enter'), discord('Buscar conversa', 'search', blurple, 'Ctrl+K'), discord('Não lido', 'bell', blurple, 'Alt+Shift+Down'), discord('Canal acima', 'arrow-up', blurple, 'Alt+Up'),
      key('Microfone do PC', 'mic', c.vermelho, { do: 'mic', op: 'toggleMute' }), muteApp('Silenciar o app', c.azul, 'discord.exe'),
      discord('Enviar arquivo', 'upload', blurple, 'Ctrl+Shift+U'), discord('Canal abaixo', 'arrow-down', blurple, 'Alt+Down'),
    ],
  },
  {
    name: 'OBS', icon: 'radio-tower', color: c.vermelho, cols: 5, rows: 4, app: /^obs studio/i, hint: 'Cenas, gravação e transmissão',
    make: ({ launch, scenes = [], inputs = [] }) => {
      const pick = (n) => key(scenes[n] || `Cena ${n + 1}`, 'clapperboard', c.roxo, { ...obs('scene'), name: scenes[n] ?? '' });
      return [
        launch, key('Transmitir', 'radio-tower', c.vermelho, obs('stream')), key('Gravar', 'circle-dot', c.vermelho, obs('record')), key('Pausar gravação', 'circle-pause', c.laranja, obs('pauseRecord')),
        ...[0, 1, 2, 3, 4].map((n) => at(n, 1, 1, 1, pick(n))),
        at(0, 2, 1, 1, key(inputs[0] || 'Mudo da fonte', 'mic-off', c.vermelho, { ...obs('mute'), name: inputs[0] ?? '' })), at(1, 2, 1, 1, key('Mostrar fonte', 'eye', c.roxo, obs('source'))),
        at(2, 2, 1, 1, key('Câmera virtual', 'video', c.verde, obs('virtualCam'))), at(3, 2, 1, 1, key('Buffer de replay', 'history', c.verde, obs('replay'))), at(4, 2, 1, 1, key('Salvar replay', 'save', c.verde, obs('saveReplay'))),
        at(0, 3, 1, 1, key('Modo estúdio', 'layers', c.ceu, obs('studio'))), at(1, 3, 1, 1, key('Levar ao ar', 'arrow-left-right', c.ceu, obs('transition'))),
        at(2, 3, 1, 1, widget('CPU', 'cpu', 'cpu')), at(3, 3, 1, 1, widget('GPU', 'gauge', 'gpu', c.verde)), at(4, 3, 1, 1, widget('Internet', 'network', 'net')),
      ];
    },
  },
  {
    name: 'Meus apps', icon: 'layout-grid', color: c.azul, cols: 5, rows: 3, hint: 'Os apps comuns que este PC tem',
    make: ({ apps }) => common.map(([name, color]) => [apps.find((a) => name.test(a.name)), color]).filter(([a]) => a).slice(0, 14)
      .map(([a, color]) => ({ ...key(a.name, 'app-window', color, open(a.target)), app: a.target })),
  },
  {
    name: 'Navegador', icon: 'globe', color: c.ceu, cols: 5, rows: 3, hint: 'Abas, zoom e páginas',
    make: () => [
      key('Nova aba', 'square-plus', c.ceu, keys('Ctrl+T')), key('Fechar aba', 'square-x', c.vermelho, keys('Ctrl+W')), key('Reabrir aba', 'history', c.ceu, keys('Ctrl+Shift+T')), key('Atualizar', 'refresh-cw', c.ceu, keys('Ctrl+R')),
      key('Aba anterior', 'arrow-left', c.azul, keys('Ctrl+Shift+Tab')), key('Próxima aba', 'arrow-right', c.azul, keys('Ctrl+Tab')), key('Página anterior', 'undo', c.azul, keys('Alt+Left')), key('Página seguinte', 'redo', c.azul, keys('Alt+Right')), key('Endereço', 'link', c.azul, keys('Ctrl+L')),
      key('Localizar', 'search', c.preto, keys('Ctrl+F')), key('Mais zoom', 'zoom-in', c.preto, keys('Ctrl+Num+')), key('Menos zoom', 'zoom-out', c.preto, keys('Ctrl+Num-')), key('Tela cheia', 'maximize-2', c.preto, keys('F11')), key('Favoritar', 'star', c.amarelo, keys('Ctrl+D')),
    ],
  },
  {
    name: 'YouTube', icon: 'tv', color: c.vermelho, cols: 5, rows: 3, hint: 'Com o vídeo aberto na tela',
    make: () => [
      key('YouTube', 'tv', c.vermelho, open('https://www.youtube.com')), key('Voltar 10 s', 'rotate-ccw', c.vermelho, keys('J')), key('Tocar e pausar', 'play', c.vermelho, keys('K')), key('Avançar 10 s', 'step-forward', c.vermelho, keys('L')),
      key('Tela cheia', 'maximize-2', c.preto, keys('F')), key('Modo cinema', 'film', c.preto, keys('T')), key('Miniplayer', 'minimize-2', c.preto, keys('I')), key('Legendas', 'languages', c.preto, keys('C')), key('Mudo', 'volume-x', c.azul, keys('M')),
      key('Próximo vídeo', 'skip-forward', c.vermelho, keys('Shift+N')), key('Volume −', 'volume-1', c.azul, volume('down')), key('Volume +', 'volume-2', c.azul, volume('up')), key('Inscrições', 'users', c.preto, open('https://www.youtube.com/feed/subscriptions')), key('Assistir depois', 'clock', c.preto, open('https://www.youtube.com/playlist?list=WL')),
    ],
  },
  {
    name: 'Windows', icon: 'monitor', color: c.verde, cols: 5, rows: 3, hint: 'Janelas, tela e energia',
    make: () => [
      key('Área de trabalho', 'monitor', c.verde, keys('Win+D')), key('Visão de tarefas', 'layout-grid', c.verde, keys('Win+Tab')), key('À esquerda', 'arrow-left', c.verde, keys('Win+Left')), key('À direita', 'arrow-right', c.verde, keys('Win+Right')),
      key('Maximizar', 'maximize-2', c.verde, windowOp('maximize')), key('Minimizar', 'minimize-2', c.verde, windowOp('minimize')), key('Capturar tela', 'camera', c.ceu, keys('Win+Shift+S')), key('Área copiada', 'clipboard', c.ceu, keys('Win+V')), key('Gerenciador', 'activity', c.ceu, keys('Ctrl+Shift+Esc')),
      key('Mais brilho', 'sun', c.amarelo, light(10, true)), key('Menos brilho', 'sun-dim', c.amarelo, light(-10, true)), key('Bloquear', 'lock', c.preto, system('lock')), key('Apagar a tela', 'monitor-off', c.preto, system('screenOff')), guarded('Segure: desligar', 'power', c.vermelho, system('shutDown')),
    ],
  },
  {
    name: 'Desempenho', icon: 'activity', color: c.roxo, cols: 4, rows: 2, hint: 'CPU, vídeo, memória e internet',
    make: () => [
      widget('CPU', 'cpu', 'cpu'), widget('GPU', 'gauge', 'gpu', c.verde), widget('Memória', 'activity', 'ram', c.roxo),
      widget('Internet', 'network', 'net'), widget('Disco', 'hard-drive', 'disk', c.amarelo), widget('', 'clock', 'clock'), key('Gerenciador', 'activity', c.preto, keys('Ctrl+Shift+Esc')),
    ],
  },
];

/** Monta as teclas de uma página pronta, com o Voltar no primeiro lugar. `app` marca as que usam o ícone de um programa. */
export function layout(ready, { apps = [], scenes, inputs } = {}) {
  const found = ready.app && apps.find((a) => ready.app.test(a.name));
  const target = found?.target ?? ready.link;
  const launch = target && { ...key(`Abrir ${ready.name}`, ready.icon, ready.color, open(target)), app: found?.target };
  const list = [at(0, 0, 1, 1, backKey()), ...ready.make({ launch, apps, scenes, inputs }).filter((i) => i?.kind)].map((i, id) => ({ ...i, id }));
  const items = list.filter((i) => i.w);
  for (const i of list) {
    if (i.w) continue;
    const spot = firstFree({ cols: ready.cols, rows: ready.rows, items });
    if (spot) items.push({ ...i, ...spot, w: 1, h: 1 });
  }
  return { items, target: found?.target };
}
