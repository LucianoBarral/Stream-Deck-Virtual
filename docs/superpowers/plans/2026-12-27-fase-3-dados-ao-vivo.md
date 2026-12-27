# Fase 3: dados ao vivo

**Objetivo:** OBS, widgets, volume por aplicativo e perfis automáticos, no deck do PC e no Android, sem passar das metas de consumo da especificação.

## Arquitetura

O PC calcula o **estado de cada tecla visível** e envia só o que mudou. Cada superfície (janela ou aparelho) informa a página que mostra. Uma thread (`live.rs`) dorme até algo mudar e liga cada fonte só enquanto alguma página visível precisa dela.

Estado de uma tecla: `value` (0 a 1), `on` (acesa), `text`, `sub`, `art` (hash da capa), `left` e `run` (timer), `off` (indisponível). Relógio e contagem do timer andam no próprio aparelho.

## Mudanças no protocolo

- aparelho→PC: `page{id}`, a página visível.
- PC→aparelho: `state{items, full}` substitui `level`.
- Item: tipo `widget` com `show` e `minutes`. `mutes` deixa de existir, porque `on` cobre todos os casos.

## Tarefas

- [x] 1. `deck-core`: alvo de volume por app, etapas do OBS e de travar perfil, widgets, regras de perfil. Testes: configuração antiga continua válida, limites, riscos
- [x] 2. `deck-windows`: volume por app, programa em foco, música tocando, CPU, RAM, senha no Gerenciador de Credenciais
- [x] 3. `deck-obs`: autenticação, estado, comandos, reconexão. Testes com servidor falso
- [x] 4. `deck-app`: estado ao vivo, timer, troca automática
- [x] 5. Interface do PC: widgets, estado das teclas, opções no editor
- [x] 6. Android: widgets e estado
- [x] 7. Testar no app real e no tablet e medir consumo
- [ ] 8. Testar com o OBS real (depende de ligar o servidor WebSocket no OBS)

## Decisões

- O OBS é sempre o deste PC (`127.0.0.1`). OBS em outro computador fica fora.
- O volume por app vale para a saída de áudio padrão.
- Com o editor aberto, a troca automática pausa, para não mudar o perfil que está sendo editado.
- Ao sair de um programa com regra, o deck volta ao perfil que estava antes.
