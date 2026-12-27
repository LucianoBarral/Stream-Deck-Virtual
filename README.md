# Stream Deck Virtual

Deck de atalhos para Windows, usado na tela do PC ou em um celular ou tablet Android na mesma rede.

![Página inicial do deck em um tablet](docs/inicio.png)

## Instalar

1. **PC:** baixe o instalador em [Releases](https://github.com/LucianoBarral/Stream-Deck-Virtual/releases/latest) e abra. O instalador não tem assinatura digital paga, então o Windows pode avisar que o editor é desconhecido: escolha **Mais informações** e **Executar assim mesmo**.
2. **Firewall:** quando o Windows perguntar, permita o acesso à rede. Sem isso o celular não encontra o PC.
3. **Android 8 ou mais novo:** baixe o APK em [Releases](https://github.com/LucianoBarral/Stream-Deck-Virtual/releases/latest) no aparelho e abra. O Android pede para permitir a instalação por fora da loja.
4. **Conectar:** no editor do PC, clique fora das teclas, escolha **Conectar aparelho** e leia o QR code com o app.

Desinstalar o app do PC é pelas Configurações do Windows.

## Montar o deck

- **Páginas prontas:** Spotify, Discord, OBS, Meus apps, Navegador, YouTube, Windows e Desempenho. Um clique cria a página e a pasta que a abre no início. Os atalhos do Spotify e do Discord trazem a janela do programa para a frente.
- **Ícones:** cada tecla aceita até quatro.
- **Ícones que reagem:** microfone, volume, tocar e pausar, brilho e OBS trocam de ícone conforme o estado. No editor, dá para escolher o ícone da tecla ativa. O Discord não informa o mudo dele: ali o ícone alterna a cada toque, e segurar a tecla acerta os dois se saírem do passo.
- **Barra de baixo:** até quatro knobs. Arraste para mudar a ordem, use o X para tirar, solte um knob pronto em cima dela para colocar, ou esconda a barra inteira.
- **Voltar:** é uma tecla, que já vem nas páginas novas. A seta no topo só aparece em páginas sem nenhuma tecla que leve de volta.

## OBS

No OBS, abra **Ferramentas, Configurações do servidor WebSocket** e marque **Ativar servidor WebSocket**. Depois informe a senha na seção **OBS** do editor.

## Gerar os arquivos de novo

```powershell
npm install
npm run tauri build                                     # instalador em target/release/bundle/nsis
cd android; ./gradlew testDebugUnitTest assembleRelease # APK em app/build/outputs/apk/release
```

Testes: `cargo test --workspace` e `npm test`.

Para uma versão nova, mude o número em `Cargo.toml`, `package.json`, `crates/deck-app/tauri.conf.json` e `android/app/build.gradle.kts` (aqui, aumente também `versionCode`).

## Chave de assinatura do Android

Fica em `%USERPROFILE%\.streamdeck-virtual`, fora do projeto: `assinatura.p12` e a senha em `assinatura.properties`. **Guarde uma cópia dos dois em lugar seguro.** O Android só aceita atualizar o app com a mesma chave. Sem ela, é preciso desinstalar e parear de novo.

## Créditos

Fonte [Barlow](licencas/Barlow-OFL.txt) e ícones [Lucide](licencas/Lucide.txt). Projeto independente, sem ligação com a Elgato, o Spotify ou o Discord.
