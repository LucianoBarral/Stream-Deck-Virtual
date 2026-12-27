/** Teclas prontas da galeria do editor. Cada uma é um item completo, sem posição nem id. */

export const colors = {
  roxo: '#7a5bd6', azul: '#2a45f0', ceu: '#2f8fe5', verde: '#3aa878', amarelo: '#f5c542', rosa: '#e0268c', vermelho: '#e5383b', laranja: '#f2762e', preto: '#17181b', branco: '#f4f4f5',
};
const c = colors;

export const key = (label, icon, color, ...tap) => ({ label, icon, color, kind: { type: 'button', tap, hold: [] } });
/** Ação que não dá para desfazer: só vale segurando a tecla. */
export const guarded = (label, icon, color, step) => ({ label, icon, color, kind: { type: 'button', tap: [], hold: [step] } });
export const widget = (label, icon, show, color = c.ceu) => ({ label, icon, color, kind: { type: 'widget', show, minutes: 5 } });
export const knob = (label, icon, color, target) => ({ label, icon, color, kind: { type: 'knob', target } });
export const slider = (label, icon, color, target) => ({ ...knob(label, icon, color, target), kind: { type: 'slider', target } });

export const open = (target) => ({ do: 'open', target, args: '' });
export const keys = (k) => ({ do: 'hotkey', keys: k });
export const media = (command) => ({ do: 'media', command });
export const volume = (op) => ({ do: 'volume', op });
export const obs = (op) => ({ do: 'obs', op, name: '' });
export const system = (op) => ({ do: 'system', op });
export const windowOp = (op) => ({ do: 'window', op, app: '' });
export const mouse = (op) => ({ do: 'mouse', op });
export const light = (value, relative) => ({ do: 'level', target: 'brightness', value, relative });

export const presets = [
  ['Mídia e som', [
    key('Tocar e pausar', 'play', c.rosa, media('playPause')),
    key('Próxima', 'skip-forward', c.rosa, media('next')),
    key('Anterior', 'skip-back', c.rosa, media('previous')),
    key('Parar', 'square', c.rosa, media('stop')),
    widget('Tocando agora', 'music', 'nowPlaying', c.rosa),
    key('Mudo', 'volume-x', c.azul, volume('toggleMute')),
    key('Volume +', 'volume-2', c.azul, volume('up')),
    key('Volume −', 'volume-1', c.azul, volume('down')),
    key('Microfone', 'mic-off', c.vermelho, { do: 'mic', op: 'toggleMute' }),
    key('Trocar saída', 'headphones', c.ceu, { do: 'device', id: '', name: '' }),
    key('Efeito sonoro', 'megaphone', c.laranja, { do: 'sound', file: '', volume: 100 }),
    key('Parar os sons', 'volume-off', c.laranja, { do: 'stopSounds' }),
  ]],
  ['Knobs e sliders', [
    knob('Volume', 'volume-2', c.azul, 'masterVolume'),
    knob('Microfone', 'mic', c.roxo, 'mic'),
    knob('Brilho', 'sun', c.amarelo, 'brightness'),
    knob('Fonte do OBS', 'radio-tower', c.vermelho, { obs: '' }),
    slider('Volume', 'volume-2', c.azul, 'masterVolume'),
    slider('Brilho', 'sun', c.amarelo, 'brightness'),
  ]],
  ['OBS e transmissão', [
    key('Transmitir', 'radio-tower', c.vermelho, obs('stream')),
    key('Gravar', 'circle-dot', c.vermelho, obs('record')),
    key('Pausar gravação', 'circle-pause', c.laranja, obs('pauseRecord')),
    key('Trocar cena', 'clapperboard', c.roxo, obs('scene')),
    key('Mudo da fonte', 'mic-off', c.roxo, obs('mute')),
    key('Mostrar fonte', 'eye', c.roxo, obs('source')),
    key('Câmera virtual', 'video', c.verde, obs('virtualCam')),
    key('Buffer de replay', 'history', c.verde, obs('replay')),
    key('Salvar replay', 'save', c.verde, obs('saveReplay')),
    key('Modo estúdio', 'layers', c.ceu, obs('studio')),
    key('Levar ao ar', 'arrow-left-right', c.ceu, obs('transition')),
  ]],
  ['Informações', [
    widget('', 'clock', 'clock'),
    widget('', 'watch', 'analog', c.azul),
    widget('Timer', 'timer', 'timer', c.laranja),
    widget('Cronômetro', 'timer', 'stopwatch', c.verde),
    widget('Contador', 'hash', 'counter', c.roxo),
    widget('CPU', 'cpu', 'cpu'),
    widget('GPU', 'gauge', 'gpu', c.verde),
    widget('Memória', 'activity', 'ram', c.roxo),
    widget('Internet', 'network', 'net', c.ceu),
    widget('Disco', 'hard-drive', 'disk', c.amarelo),
    widget('Bateria', 'battery-medium', 'battery', c.verde),
  ]],
  ['Janelas', [
    key('Área de trabalho', 'monitor', c.verde, keys('Win+D')),
    key('Visão de tarefas', 'layout-grid', c.verde, keys('Win+Tab')),
    key('Trocar janela', 'app-window', c.verde, keys('Alt+Tab')),
    key('À esquerda', 'arrow-left', c.verde, keys('Win+Left')),
    key('À direita', 'arrow-right', c.verde, keys('Win+Right')),
    key('Maximizar', 'maximize-2', c.verde, windowOp('maximize')),
    key('Minimizar', 'minimize-2', c.verde, windowOp('minimize')),
    key('Sempre visível', 'pin', c.verde, windowOp('pin')),
    key('Fechar janela', 'square-x', c.vermelho, windowOp('close')),
    key('Outro monitor', 'screen-share', c.verde, keys('Win+Shift+Right')),
    key('Nova área', 'square-plus', c.verde, keys('Win+Ctrl+D')),
    key('Próxima área', 'step-forward', c.verde, keys('Win+Ctrl+Right')),
  ]],
  ['Sistema', [
    key('Bloquear', 'lock', c.preto, system('lock')),
    key('Apagar a tela', 'monitor-off', c.preto, system('screenOff')),
    key('Mais brilho', 'sun', c.amarelo, light(10, true)),
    key('Menos brilho', 'sun-dim', c.amarelo, light(-10, true)),
    key('Capturar tela', 'camera', c.ceu, keys('Win+Shift+S')),
    key('Gerenciador', 'activity', c.preto, keys('Ctrl+Shift+Esc')),
    key('Configurações', 'settings', c.preto, open('ms-settings:')),
    key('Emojis', 'smile', c.amarelo, keys('Win+.')),
    key('Área copiada', 'clipboard', c.preto, keys('Win+V')),
    key('Bluetooth', 'bluetooth', c.azul, open('ms-settings:bluetooth')),
    guarded('Segure: suspender', 'moon', c.preto, system('sleep')),
    guarded('Segure: sair', 'log-out', c.laranja, system('signOut')),
    guarded('Segure: reiniciar', 'rotate-ccw', c.laranja, system('restart')),
    guarded('Segure: desligar', 'power', c.vermelho, system('shutDown')),
  ]],
  ['Edição e escrita', [
    key('Copiar', 'copy', c.branco, keys('Ctrl+C')),
    key('Colar', 'clipboard', c.branco, keys('Ctrl+V')),
    key('Recortar', 'scissors', c.branco, keys('Ctrl+X')),
    key('Desfazer', 'undo', c.branco, keys('Ctrl+Z')),
    key('Refazer', 'redo', c.branco, keys('Ctrl+Y')),
    key('Salvar', 'save', c.branco, keys('Ctrl+S')),
    key('Localizar', 'search', c.branco, keys('Ctrl+F')),
    key('Imprimir', 'printer', c.branco, keys('Ctrl+P')),
    key('Mais zoom', 'zoom-in', c.branco, keys('Ctrl+Num+')),
    key('Menos zoom', 'zoom-out', c.branco, keys('Ctrl+Num-')),
    key('Digitar texto', 'type', c.ceu, { do: 'text', text: '' }),
  ]],
  ['Internet', [
    key('Abrir site', 'globe', c.ceu, open('https://')),
    key('YouTube', 'tv', c.vermelho, open('https://www.youtube.com')),
    key('Twitch', 'message-circle', c.roxo, open('https://www.twitch.tv')),
    key('Nova aba', 'square-plus', c.ceu, keys('Ctrl+T')),
    key('Reabrir aba', 'history', c.ceu, keys('Ctrl+Shift+T')),
    key('Atualizar', 'refresh-cw', c.ceu, keys('Ctrl+R')),
    key('Chamar endereço', 'webhook', c.verde, { do: 'web', url: '', method: 'GET', body: '' }),
  ]],
  ['Mouse', [
    key('Clicar', 'mouse-pointer-click', c.preto, mouse('left')),
    key('Clique duplo', 'mouse', c.preto, mouse('double')),
    key('Botão direito', 'mouse-pointer', c.preto, mouse('right')),
    key('Botão do meio', 'mouse', c.preto, mouse('middle')),
    key('Rolar para cima', 'arrow-up', c.preto, mouse('scrollUp')),
    key('Rolar para baixo', 'arrow-down', c.preto, mouse('scrollDown')),
  ]],
  ['Navegar no deck', [
    key('Voltar', 'arrow-left', c.preto, { do: 'back' }),
    key('Travar perfil', 'lock', c.amarelo, { do: 'lockProfile' }),
  ]],
];
