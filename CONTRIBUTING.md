# Como contribuir

Relatos de problemas, ideias e correções são bem-vindos.

## Relatar um problema ou sugerir algo

Use os [formulários de Issues](https://github.com/LucianoBarral/Stream-Deck-Virtual/issues/new/choose). Antes, veja os [problemas comuns](docs/problemas.md). Falhas de segurança têm [outro caminho](SECURITY.md).

Não envie o `identity.json` nem o `devices.json` da sua pasta de configuração.

## Enviar código

1. Prepare o ambiente com o [guia de desenvolvimento](docs/desenvolvimento.md).
2. Para mudanças grandes, abra uma Issue antes, para combinar o caminho.
3. Faça um pull request pequeno, com um assunto só.
4. Rode `npm test` e `cargo test --workspace`. Se mexeu no Android, também `./gradlew testDebugUnitTest`.

## O que guia as decisões

- **Leveza vem primeiro.** Prefira avisos do sistema a consultas repetidas, e só calcule o que está na tela.
- **O PC decide, a tela desenha.** Regras não se repetem no Android.
- **O aparelho não conhece os comandos.** Nada do que está configurado em uma tecla sai do PC.
- **Dados reais.** Se um número não pode ser medido, ele não aparece.
- **Textos em português claro**, dizendo o que aconteceu e o que fazer.

## Licença

Ao enviar uma mudança, você concorda em publicá-la com a [licença MIT](LICENSE) do projeto.
