# Stream Deck virtual: design da v1

Data: 2026-12-27
Status: aprovado e entregue. Documento histórico: o estado atual está em [arquitetura](../arquitetura.md).

## Objetivo

Um stream deck virtual melhor que o físico, com app para Windows e Android, visual animado e profissional, e **o menor consumo possível no PC e no celular**. Quando leveza e outro requisito brigarem, a leveza vence, exceto se quebrar uma função da v1.

## Limites de consumo

São metas. Nenhuma foi medida ainda. Cada fase só termina com as medições registradas, e uma meta estourada é tratada como defeito.

| Onde | Situação | Meta |
|---|---|---|
| PC | Só na bandeja, um celular conectado | até 25 MB de memória privada, CPU média abaixo de 0,5% |
| PC | Editor aberto, somando os processos do WebView2 | até 250 MB |
| PC | Instalador | até 10 MB |
| Android | Deck aberto e parado | até 120 MB (PSS), nenhum quadro desenhado sem mudança |
| Android | APK de release | até 8 MB |
| Ambos | Toque até o início da ação, no Wi-Fi local | p95 de até 50 ms |

Latência, bateria e vibração só podem ser validadas em um celular real.

## Stack

- **PC:** Rust em processo único, com Tauri 2 e Svelte apenas para as janelas.
- **Android:** Kotlin e Jetpack Compose nativos, minSdk 26, compileSdk 35, R8 ativado. Sem WebView.

O custo aceito é desenhar as teclas duas vezes, uma em Svelte e outra em Compose. Os valores visuais (cores, raios, molas) ficam em um único arquivo de tokens, que gera código para os dois lados.

## Regras de leveza

1. Fechar o editor destrói a janela e libera o WebView2. O núcleo continua na bandeja.
2. O deck flutuante abre por atalho e é destruído 60 segundos depois de escondido.
3. Usar eventos do Windows em vez de consulta periódica para janela em foco, volume e mídia.
4. CPU e RAM são lidas uma vez por segundo, e só enquanto algum deck mostra esses widgets.
5. O celular informa a página visível. O PC envia só mudanças dessa página.
6. Animações usam transformação e opacidade. Sem blur em tempo real, sem partículas e sem laço contínuo. A luz das teclas é uma textura pronta.
7. Fora da tela, o app Android fecha a conexão. Não há serviço em segundo plano.

## Componentes

### PC

| Módulo | Responsabilidade | Depende de |
|---|---|---|
| `deck-core` | Modelo, validação, navegação, macros, persistência | nada do Windows |
| `deck-windows` | Teclado, áudio, mídia, janelas, apps, métricas | APIs do Windows |
| `deck-obs` | Cliente do obs-websocket v5 | rede |
| `deck-server` | Pareamento, conexões, envio de estado | `deck-core` |
| `deck-app` | Bandeja, janelas Tauri, ligação dos módulos | todos |

`deck-core` conversa com os demais por interfaces, para ser testado sem Windows, OBS ou rede.

### Android

- `link`: descoberta, conexão, reconexão e chave do aparelho.
- `deck`: estado recebido, grade e teclas em Compose.
- `pairing`: leitura do QR code e entrada manual.

## Modelo de dados

- **Perfil:** nome, regras de ativação por executável e páginas.
- **Página:** número de colunas e linhas, e uma lista de itens. Uma pasta é um item que aponta para outra página.
- **Item:** posição, largura, altura, aparência e tipo (botão, slider, knob, widget ou pasta).
- **Ação:** toque e toque longo têm uma lista de etapas cada um. Uma macro é uma lista com mais de uma etapa.

Itens não podem se sobrepor nem sair da grade. A configuração é um JSON versionado em `%APPDATA%`, gravado em arquivo temporário e depois renomeado, com a última versão válida guardada como backup. Imagens são reduzidas na importação e identificadas por hash, para o celular baixar cada uma só uma vez.

## Funções da v1

- **Ações:** abrir app, site ou arquivo; atalho de teclado; digitar texto; mídia; volume geral e por app; trocar página ou perfil; pausa; macro.
- **OBS:** trocar cena, gravar, transmitir e mutar fonte, com o estado real no botão.
- **Widgets:** CPU, RAM, relógio, timer e música tocando.
- **Perfis automáticos** pelo programa em foco, com opção de travar o perfil atual.
- **Editor:** arrastar e soltar, redimensionar, desfazer e refazer, importar e exportar perfil.
- **Vários aparelhos** ao mesmo tempo, cada um na sua página.

Fora da v1: Twitch, Discord, Spotify, plugins, iOS, uso pela internet e contas.

## Comunicação e segurança

1. O PC gera um certificado próprio e abre um WebSocket com TLS na rede local.
2. O QR code traz endereço, porta, impressão digital do certificado e um código de uso único, válido por 2 minutos.
3. O celular só aceita o certificado com aquela impressão digital. Ele recebe uma chave própria, protegida pelo Android Keystore. O PC guarda apenas o hash dela.
4. Se o IP mudar, o celular reencontra o PC por mDNS e confere o mesmo certificado.
5. Cada aparelho pode ser revogado no PC, o que derruba a conexão na hora.

O celular envia apenas página visível, pressionar, soltar e valor de slider ou knob, sempre com o identificador do item. **O protocolo não tem mensagem para enviar um comando.** O PC valida o identificador e executa o que está configurado.

O QR é lido pelo leitor do Google Play Services, que mantém o APK pequeno e dispensa a permissão de câmera. Sem Play Services, o usuário digita o mesmo conteúdo em texto.

Perfis importados podem abrir programas. Por isso, a importação lista essas ações e pede confirmação antes de ativar o perfil. A senha do OBS fica no Gerenciador de Credenciais do Windows e nunca entra na exportação.

## Falhas

| Situação | Comportamento |
|---|---|
| Wi-Fi cai | Teclas esmaecem, toques são ignorados e a reconexão usa espera crescente de até 10 s |
| Toque durante a queda | Descartado, nunca executado depois |
| Slider ou tecla presa na queda | O PC solta qualquer tecla mantida por aquele aparelho |
| Ação falha | A tecla mostra o erro, e o editor mostra o motivo |
| Macro em andamento | Tocar de novo cancela; uma etapa com erro interrompe o restante |
| OBS fechado | Teclas do OBS ficam indisponíveis e voltam sozinhas |
| Configuração corrompida | Carrega o backup, avisa e preserva o arquivo com problema |

Limitação conhecida: o Windows bloqueia atalhos enviados para programas executados como administrador.

## Visual

Equipamento de estúdio: fundo grafite, teclas com profundidade física e luz própria.

- **Toque:** a tecla afunda, a luz vaza para as vizinhas e volta com mola. A resposta visual é imediata, sem esperar o PC.
- **Resultado:** a confirmação ou o erro vem do PC e aparece como uma mudança curta de luz.
- **Pasta:** a página nova se abre a partir da tecla tocada.
- **Parado:** nada se move, exceto dados que mudaram.
- **Tela OLED:** modo de descanso com fundo preto e brilho reduzido.
- **Acessibilidade:** respeita a redução de movimento, e estado nunca é indicado só por cor.

## Testes

- `deck-core`: testes unitários de validação, navegação, macros, migração e recuperação.
- `deck-server`: testes de integração para pareamento, código expirado, certificado errado, revogação e item inexistente.
- `deck-obs`: servidor falso nos testes automáticos, depois OBS real.
- `deck-windows`: teste em apps reais, com o efeito observado.
- Android: testes do estado e da reconexão, e o fluxo completo no emulador.
- Consumo: script que mede memória, CPU e tamanhos contra a tabela de metas.

## Fases

1. **Windows utilizável:** núcleo, bandeja, editor, deck flutuante e ações básicas.
2. **Android:** pareamento, deck nativo, vários aparelhos.
3. **Dados ao vivo:** OBS, widgets, volume por app e perfis automáticos.
4. **Entrega:** instalador, APK assinado e medição final.

Cada fase tem seu próprio plano e termina com algo que funciona.
