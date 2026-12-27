# Arquitetura

[← Voltar](../README.md)

## Princípio

O PC sabe de tudo, e as telas só desenham. O deck do PC e o aparelho Android recebem o mesmo estado, já pronto, e devolvem apenas toques. Assim os dois nunca discordam, e o aparelho nunca conhece os comandos configurados.

## Módulos

| Módulo | Responsabilidade | Depende de |
|---|---|---|
| [`deck-core`](../crates/deck-core) | Modelo, validação, macros e gravação em disco | Nada do Windows |
| [`deck-windows`](../crates/deck-windows) | Teclado, mouse, som, brilho, janelas, mídia e medições | APIs do Windows |
| [`deck-obs`](../crates/deck-obs) | Cliente do obs-websocket v5 | Rede local do PC |
| [`deck-server`](../crates/deck-server) | Pareamento, conexões e envio de estado | `deck-core` |
| [`deck-app`](../crates/deck-app) | Bandeja, janelas, estado ao vivo e ligação entre os módulos | Todos |
| [`ui`](../ui) | Editor e deck do PC, em Svelte | Comandos do `deck-app` |
| [`android`](../android) | App nativo, em Compose | Protocolo do `deck-server` |

`deck-core` conversa com os outros por interfaces, por isso é testado sem Windows, OBS ou rede.

## O caminho de um toque

```mermaid
sequenceDiagram
  participant A as Aparelho
  participant S as deck-server
  participant P as deck-app
  participant E as Engine (deck-core)
  participant W as Windows ou OBS
  A->>A: anima a tecla na hora
  A->>S: press {id, hold}
  S->>P: confere se o aparelho ainda é aceito
  P->>P: procura as ações deste id
  P->>E: executa a lista em outra thread
  E->>W: cada ação, na ordem
  W-->>P: "o som mudou"
  P-->>A: state {só as teclas que mudaram}
  E-->>A: action {done ou failed}
```

## Estado ao vivo

Fica em [`live.rs`](../crates/deck-app/src/live.rs). Uma thread dorme até algo mudar, recalcula as teclas visíveis e envia só as diferenças.

- Cada tela informa a página que mostra. O que não está visível não é calculado.
- Volume, mídia, janela em foco e OBS avisam quando mudam. Ninguém fica perguntando.
- CPU, GPU, memória e internet são lidos uma vez por segundo, e só com um desses widgets na tela.
- Relógio e timers andam na própria tela, sem mensagens.
- `state_icon` escolhe o ícone que combina com o estado, dentro da mesma família. Um ícone escolhido pelo usuário só é trocado pelo `iconOn` dele.

## Teclas de dois estados

Quando o programa não informa o estado, como o Discord, a tecla guarda o próprio. O toque alterna, e uma falha desfaz a troca. O toque longo pode repetir a ação sem alternar, para corrigir um desencontro.

## Atualização

O PC ([`update.rs`](../crates/deck-app/src/update.rs)) e o Android ([`Updater.kt`](../android/app/src/main/java/app/streamdeckvirtual/deck/Updater.kt)) leem um arquivo pequeno da versão mais nova no GitHub, no máximo a cada 6 horas quando dá certo. O pacote só é instalado depois de conferido. O PC espera o deck ficar parado e reabre na bandeja; o Android instala ao sair do app, se já tiver permissão.

## Regras de leveza

1. Fechar o editor destrói a janela e libera o WebView2. O resto continua na bandeja.
2. O deck do PC é destruído 60 segundos depois de escondido.
3. Eventos do Windows no lugar de consultas periódicas.
4. Animações usam só transformação e opacidade, e nada se move parado.
5. Sem aparelho conectado nem convite aberto, o PC não escuta a rede.
6. O app Android não tem serviço em segundo plano.

Para medir, use [`scripts/medir-consumo.ps1`](../scripts/medir-consumo.ps1).

## Visual em um lugar só

Cores, raios e molas ficam em [`ui/tokens.json`](../ui/tokens.json). `npm run tokens` gera o CSS do PC e os recursos do Android, incluindo ícones e fontes, a partir das mesmas fontes.

## Falhas

| Situação | O que acontece |
|---|---|
| A rede cai | As teclas esmaecem, os toques são descartados e o aparelho tenta de novo sozinho |
| Uma ação falha | A tecla mostra o erro, e a macro para. O motivo detalhado só aparece no PC |
| O OBS fecha | As teclas dele ficam indisponíveis até ele voltar |
| O aparelho não acompanha o envio | É desconectado, e recebe o estado inteiro ao voltar |
| A configuração se corrompe | O app abre a última cópia boa e preserva o arquivo com problema |
