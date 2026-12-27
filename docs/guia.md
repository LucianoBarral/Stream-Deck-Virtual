# Guia de uso

[← Voltar](../README.md)

- [O editor](#o-editor)
- [Colocar e arrumar teclas](#colocar-e-arrumar-teclas)
- [Páginas e pastas](#páginas-e-pastas)
- [Ações, segundo toque e toque longo](#ações-segundo-toque-e-toque-longo)
- [Ícones](#ícones)
- [Barra de knobs](#barra-de-knobs)
- [Perfis](#perfis)
- [OBS](#obs)
- [O deck na tela do PC](#o-deck-na-tela-do-pc)
- [Celulares e tablets](#celulares-e-tablets)

## O editor

![Editor](imagens/editor.png)

- **Esquerda:** perfis, páginas, páginas prontas, peças e teclas prontas.
- **Centro:** o deck, com o estado ao vivo.
- **Direita:** opções da tecla marcada. Sem nenhuma marcada, mostra as opções da página, do perfil, do OBS e dos aparelhos.

Tudo é salvo sozinho. Os aparelhos conectados mudam na hora.

| Atalho | O que faz |
|---|---|
| `Ctrl+Z` | Desfaz |
| `Ctrl+Y` ou `Ctrl+Shift+Z` | Refaz |
| `Ctrl+D` | Duplica a tecla marcada |
| Setas | Movem a tecla marcada |
| `Shift` + setas | Mudam o tamanho dela |
| `Delete` | Exclui |
| `Esc` | Desmarca |

## Colocar e arrumar teclas

- **Tecla pronta:** clique para colocar no primeiro espaço livre, ou arraste até o lugar.
- **Peça vazia:** botão, pasta, slider, knob ou widget, para configurar do zero.
- **Mover:** arraste. **Mudar o tamanho:** puxe a bolinha no canto da tecla marcada.
- **Grade:** mude o número de linhas e colunas nas opções da página, de 1 a 12.

A lista completa está em [ações e teclas](acoes.md).

## Páginas e pastas

Uma **pasta** é uma tecla que abre outra página. Ela tem o canto dobrado.

Uma **página pronta** cria tudo de uma vez: a página, as teclas e a pasta no Início.

| Página | O que traz |
|---|---|
| Spotify | Música tocando, controles, curtir, busca e volume |
| Discord | Mudo, ensurdecer, atender, canais e volume |
| OBS | Cenas, gravação, transmissão, fontes e replay |
| Meus apps | Os programas comuns que o seu PC tem |
| Navegador | Abas, zoom e páginas |
| YouTube | Controles do vídeo |
| Windows | Janelas, captura, brilho e bloqueio |
| Desempenho | CPU, GPU, memória, internet e disco |

Para sair de uma página, use a tecla **Voltar**, que já vem nas páginas novas. O gesto de voltar do Android não sai da página, para evitar toques sem querer. Se uma página não tiver nenhuma saída, o deck mostra uma seta no topo.

## Ações, segundo toque e toque longo

Cada botão tem três listas de ações:

- **Ao tocar:** o uso comum. Com mais de uma ação, vira uma macro, executada na ordem.
- **No segundo toque:** opcional. Os toques passam a alternar entre as duas listas, e a tecla fica acesa no segundo estado.
- **Ao segurar:** opcional.

Durante uma macro, tocar de novo cancela o que falta. Se uma ação falha, as seguintes não são executadas e o estado do segundo toque volta ao que era. Use **Pausa** entre as ações quando um programa precisar de tempo, e **Testar** para experimentar sem sair do editor.

Ações que não dão para desfazer, como desligar o PC, já vêm prontas só no toque longo.

## Ícones

![Opções de ícones](imagens/icones.png)

Cada tecla aceita até **quatro ícones**. Escolha na lista, com busca em inglês, ou use uma **Imagem** sua em PNG, JPG ou WebP. Teclas que abrem um programa podem usar o ícone dele.

### Ícones que reagem

| Tecla | O que muda |
|---|---|
| Microfone | Cortado no mudo |
| Mudo, volume geral e de programas | X no mudo, e mais ou menos ondas conforme o volume |
| Tocar e pausar | Pausa enquanto algo toca |
| Brilho | Sol cheio ou fraco |
| OBS | Gravação, transmissão, pausa, fonte, câmera virtual e mudo |
| Travar perfil | Cadeado aberto ou fechado |

A troca automática acontece quando a tecla usa o ícone comum da função. Para usar outro ícone ou uma imagem, clique em **Auto**, abaixo dos ícones, e escolha o que aparece com a tecla ativa.

**Discord:** ele não informa o próprio mudo. As teclas **Mudo** e **Ensurdecer** da página pronta alternam o ícone a cada toque. Se você se mutar por outro lugar e o ícone ficar trocado, **segure a tecla**: isso manda o atalho sem mudar o ícone, e os dois voltam a combinar.

## Barra de knobs

![Barra de knobs](imagens/barra.png)

Fica embaixo, em todas as páginas do perfil, com até quatro knobs. Gire arrastando e toque para a ação rápida, como o mudo.

- **Colocar:** solte um knob pronto em cima dela.
- **Mudar a ordem:** arraste, ou use as setas do teclado.
- **Tirar um:** use o X.
- **Esconder a barra:** os knobs continuam guardados para quando você a colocar de volta.

## Perfis

Um perfil é um deck inteiro, com suas páginas e sua barra.

- **Troca automática:** nas opções do perfil, adicione os programas que o ativam. Ao sair deles, o deck volta ao perfil anterior. Com o editor aberto, a troca fica em pausa.
- **Travar o perfil atual:** desliga a troca automática por um tempo.
- **Exportar e importar:** leva um perfil para outro PC, com as imagens. Antes de importar, o app lista o que as teclas podem fazer no seu PC. **Só importe perfis de quem você confia.**

## OBS

1. No OBS, abra **Ferramentas**, **Configurações do servidor WebSocket**, e marque **Ativar servidor WebSocket**.
2. No mesmo lugar, em **Mostrar informações de conexão**, veja a senha.
3. No editor do deck, com nenhuma tecla marcada, ligue a conexão na seção **OBS** e informe a senha.

Funciona com o OBS do mesmo PC. Com ele fechado, as teclas ficam apagadas e voltam sozinhas quando ele abre.

## O deck na tela do PC

`Ctrl+Alt+D` mostra ou esconde o deck. Dá para mudar o atalho em **Deck na tela**. O deck não rouba o foco, então os atalhos vão para o programa que você está usando.

## Celulares e tablets

- A tela não apaga enquanto o app está aberto.
- Cada aparelho mostra a sua própria página.
- Se a conexão cair, as teclas ficam apagadas até ela voltar. Toques feitos nesse tempo são descartados, nunca executados depois.
- Para desconectar um aparelho de vez, remova-o em **Celulares e tablets**.
