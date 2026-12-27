# Desenvolvimento

[← Voltar](../README.md)

## Ferramentas

| Para | Precisa de |
|---|---|
| App do PC | Windows 10 ou 11, [Rust](https://rustup.rs) estável com as ferramentas de C++ do Visual Studio, e [Node.js](https://nodejs.org) 22 ou mais novo |
| App Android | JDK 17 ou 21 e o Android SDK 35 |

O WebView2, usado pela interface, já vem no Windows 11.

## Rodar

```powershell
git clone https://github.com/LucianoBarral/Stream-Deck-Virtual.git
cd Stream-Deck-Virtual
npm install
npm run tauri dev
```

Feche antes o app instalado: só um funciona por vez, e os dois usam a mesma configuração.

## Testar

```powershell
npm run build            # necessário uma vez, antes do cargo
npm test                 # regras da grade e páginas prontas
cargo test --workspace   # modelo, servidor, OBS e Windows
cd android
./gradlew testDebugUnitTest
```

Alguns testes ficam marcados como `ignored`, porque mudam o som ou o brilho do PC de verdade. Para rodá-los: `cargo test -p deck-windows -- --ignored`.

## Gerar os arquivos

```powershell
npm run tauri build      # instalador em target/release/bundle/nsis
cd android
./gradlew assembleRelease # APK em app/build/outputs/apk/release
```

O programa pronto guarda os caminhos das bibliotecas, e eles incluem o seu nome de usuário. Para publicar sem isso, defina antes:

```powershell
$env:RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE\.cargo=cargo"
```

## Assinatura do APK

A chave fica **fora do projeto**, em `%USERPROFILE%\.streamdeck-virtual`: `assinatura.p12`, com o nome de chave `deck`, e `assinatura.properties`, com a linha `senha=…`. Sem ela, o APK sai sem assinatura e não instala.

Guarde uma cópia dos dois arquivos em lugar seguro e nunca os envie ao repositório. O Android só atualiza um app com a mesma chave.

## Publicar uma versão

1. Mude o número em `Cargo.toml`, `package.json` e `crates/deck-app/tauri.conf.json`. Se o Android mudou, também em `android/app/build.gradle.kts`, aumentando o `versionCode`.
2. Escreva as novidades no [`CHANGELOG.md`](../CHANGELOG.md).
3. Rode os testes, gere o instalador e o APK, e experimente os dois.
4. Crie a versão no GitHub, com os arquivos e o SHA-256 de cada um.

## Onde fica cada coisa

```text
crates/
  deck-core/      modelo, validação, macros e gravação
  deck-windows/   teclado, som, brilho, janelas e medições
  deck-obs/       conexão com o OBS
  deck-server/    pareamento e conexão com os aparelhos
  deck-app/       bandeja, janelas e estado ao vivo
ui/               editor e deck do PC (Svelte)
  tokens.json     cores, raios e molas dos dois apps
  src/lib/        regras da grade, teclas e páginas prontas
android/          app Android (Kotlin e Compose)
scripts/          geração de recursos e medição de consumo
docs/             esta documentação
licencas/         licenças da fonte e dos ícones
```

## Receitas

**Nova ação:** adicione em `Step`, em `model.rs`, decida em `risks` se ela merece aviso ao importar, execute em `deck-app` e ofereça em `ui/src/Steps.svelte`.

**Nova tecla ou página pronta:** `ui/src/lib/presets.js` ou `ui/src/lib/pages.js`. O teste confere se tudo cabe e se os ícones existem.

**Novo ícone:** importe em `ui/src/lib/icons.js` e rode `npm run tokens`, que o leva para o Android.
