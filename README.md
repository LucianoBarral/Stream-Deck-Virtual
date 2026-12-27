<div align="center">

<img src="crates/deck-app/icons/128x128.png" width="96" alt="">

# Stream Deck Virtual

**Um deck de atalhos para o seu PC, na tela do Windows ou em um celular ou tablet Android.**

[![Testes](https://github.com/LucianoBarral/Stream-Deck-Virtual/actions/workflows/testes.yml/badge.svg)](https://github.com/LucianoBarral/Stream-Deck-Virtual/actions/workflows/testes.yml)
[![Versão](docs/imagens/selos/versao.svg)](https://github.com/LucianoBarral/Stream-Deck-Virtual/releases/latest)
![Windows](docs/imagens/selos/windows.svg)
![Android](docs/imagens/selos/android.svg)
[![Licença MIT](docs/imagens/selos/licenca.svg)](LICENSE)

[**Baixar**](https://github.com/LucianoBarral/Stream-Deck-Virtual/releases/latest) · [Instalar](docs/instalacao.md) · [Guia de uso](docs/guia.md) · [Problemas comuns](docs/problemas.md) · [Novidades](CHANGELOG.md)

<img src="docs/imagens/tablet.png" width="820" alt="Página inicial do deck em um tablet, com pastas de programas, relógio, controles de música, volume e microfone">

</div>

## O que ele faz

- **Teclas que mostram o estado real.** O microfone aparece cortado no mudo, tocar vira pausa, o alto-falante acompanha o volume e as teclas do OBS acendem quando algo está no ar.
- **Vários tamanhos e tipos.** Botões, pastas, sliders, knobs e widgets, em uma grade de até 12 × 12. Uma tecla pode ocupar vários espaços e ter até quatro ícones.
- **Macros.** Toque, segundo toque e toque longo têm listas de ações próprias.
- **Páginas prontas.** Spotify, Discord, OBS, YouTube, Navegador, Windows, Desempenho e Meus apps, com um clique.
- **Atualização automática.** O PC e o Android buscam as versões novas aqui no GitHub. Você baixa uma vez só.
- **Dados ao vivo.** CPU, GPU, memória, internet, disco, bateria, relógio, timer, cronômetro, contador e a música tocando, com capa.
- **Barra de knobs.** Até quatro, visíveis em todas as páginas. Dá para trocar, reordenar ou esconder.
- **Perfis automáticos.** O deck muda sozinho conforme o programa em uso.
- **Vários aparelhos ao mesmo tempo**, cada um na sua página.
- **Leve e local.** Instalador e APK têm cerca de 2 MB cada. Sem conta, sem nuvem e sem anúncios.

| Editor no PC | Barra de knobs |
|---|---|
| <img src="docs/imagens/editor.png" alt="Editor com a lista de páginas, o deck no centro e as opções à direita"> | <img src="docs/imagens/barra.png" alt="Deck com a barra de quatro knobs embaixo"> |

As imagens do editor e da barra usam dados de exemplo.

## Começar em 3 passos

1. **No PC:** baixe o instalador em [Releases](https://github.com/LucianoBarral/Stream-Deck-Virtual/releases/latest) e abra.
2. **No Android (opcional):** baixe o APK na mesma página e instale.
3. **Conecte:** no editor do PC, em **Celulares e tablets**, clique em **Conectar aparelho** e leia o QR code com o app.

O instalador não tem assinatura digital paga, então o Windows pode avisar que o editor é desconhecido. O [guia de instalação](docs/instalacao.md) explica esse aviso, o firewall e como conferir o arquivo baixado.

## Documentação

| Para usar | Para entender e desenvolver |
|---|---|
| [Instalação](docs/instalacao.md) | [Arquitetura](docs/arquitetura.md) |
| [Guia de uso](docs/guia.md) | [Protocolo entre PC e aparelho](docs/protocolo.md) |
| [Todas as ações e teclas](docs/acoes.md) | [Arquivo de configuração](docs/configuracao.md) |
| [Problemas comuns](docs/problemas.md) | [Desenvolvimento](docs/desenvolvimento.md) |
| [Novidades de cada versão](CHANGELOG.md) | [Como contribuir](CONTRIBUTING.md) |
| [Segurança e privacidade](SECURITY.md) | [Plano original do projeto](docs/historico/) |

## Por dentro

O app do PC é um processo em **Rust** com **Tauri 2**, e a interface em **Svelte 5** só existe enquanto uma janela está aberta. O app Android é nativo, em **Kotlin** e **Jetpack Compose**. Os dois conversam pela rede local, com criptografia.

```mermaid
flowchart LR
  A["Celular ou tablet<br>Kotlin + Compose"] <-->|"WebSocket com TLS<br>rede local"| S[deck-server]
  subgraph PC["PC com Windows"]
    S --> C["deck-app"]
    U["Editor e deck<br>Svelte"] <--> C
    C --> K["deck-core<br>modelo e macros"]
    C --> W["deck-windows<br>teclado, som, janelas"]
    C --> O["deck-obs"]
  end
  O <-->|WebSocket| B[OBS Studio]
```

## Limites conhecidos

- O PC precisa ser Windows, e o aparelho precisa ser Android. Não há versão para iPhone.
- PC e aparelho precisam estar na mesma rede.
- O Windows bloqueia atalhos enviados para programas abertos como administrador.
- O Discord não informa quando você se muta dentro dele. O ícone dessas teclas alterna a cada toque, e segurar a tecla corrige se ele sair do passo.
- O brilho só funciona em monitores com DDC/CI.

## Licença

[MIT](LICENSE). Você pode usar, mudar e distribuir, até em projetos pagos, desde que mantenha o aviso de licença. A fonte e os ícones têm as próprias licenças, na pasta [`licencas`](licencas).

## Créditos

Fonte [Barlow](licencas/Barlow-OFL.txt) e ícones [Lucide](licencas/Lucide.txt).

Projeto independente, sem ligação com a Elgato, o Spotify, o Discord, o OBS ou qualquer outra marca citada.
