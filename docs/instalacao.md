# Instalação

[← Voltar](../README.md)

## No PC

**Precisa de:** Windows 10 ou 11, de 64 bits.

1. Abra [Releases](https://github.com/LucianoBarral/Stream-Deck-Virtual/releases/latest) e baixe o arquivo que termina em `-instalador.exe`.
2. Abra o arquivo. Se aparecer **O Windows protegeu o computador**, clique em **Mais informações** e depois em **Executar assim mesmo**.
3. Siga o instalador. Ele instala só para o seu usuário e não pede senha de administrador.

O aviso aparece porque o programa não tem assinatura digital paga. Se quiser, confira antes se o arquivo é o mesmo que foi publicado: compare o resultado deste comando com o código da página da versão.

```powershell
Get-FileHash .\Stream-Deck-Virtual-*-instalador.exe
```

O app fica na bandeja, perto do relógio. **Clique no ícone** para mostrar ou esconder o deck. Com o **botão direito**, você abre o editor ou sai.

## No Android

**Precisa de:** Android 8 ou mais novo, na mesma rede do PC.

1. No aparelho, abra a mesma página de [Releases](https://github.com/LucianoBarral/Stream-Deck-Virtual/releases/latest) e baixe o arquivo `.apk`.
2. Abra o arquivo. O Android pede permissão para instalar por fora da loja: permita para o navegador que você usou.

## Conectar os dois

1. No editor do PC, clique fora das teclas para ver as opções da página.
2. Em **Celulares e tablets**, clique em **Conectar aparelho**. Aparece um QR code.
3. No aparelho, toque em **Ler QR code**. Sem câmera ou sem o leitor do Google, toque em **Digitar o código**.
4. Se o Windows perguntar sobre a rede, clique em **Permitir**. Sem isso, o aparelho não encontra o PC.

O código vale por 2 minutos e para um aparelho. Para conectar outro, gere um código novo. Depois do primeiro uso, o aparelho reconecta sozinho, mesmo que o endereço do PC mude.

## Atualizar

A partir da 1.4.0, os dois apps se atualizam sozinhos. Quem tem uma versão anterior instala a nova à mão, uma última vez.

**No PC**, o app procura versões novas ao abrir e a cada 6 horas. Ele baixa em segundo plano e instala quando as janelas estão fechadas e ninguém toca no deck há 10 minutos. Ele não reinicia com um timer ou cronômetro em uso, nem com uma tecla de dois estados ligada. Para não esperar, abra o editor e clique em **Atualizar para…** ou, em **Atualizações**, em **Procurar agora**.

**No Android**, o app procura enquanto está aberto. Com a versão nova baixada, aparece o botão **Atualizar para…** no canto de cima.

1. Toque no botão.
2. Na primeira vez, o Android pede para permitir que o Stream Deck Virtual instale apps. Permita.
3. Confirme a atualização.

No Android 12 ou mais novo, depois dessa permissão, as próximas entram sozinhas quando você sai do app. Alguns aparelhos ainda podem pedir a confirmação.

Seu deck, seus perfis e os aparelhos conectados continuam lá.

## Desinstalar

- **PC:** Configurações do Windows, **Aplicativos**, **Stream Deck Virtual**.
- **Android:** como qualquer outro app.

Seu deck fica guardado em `%APPDATA%\app.streamdeckvirtual.desktop`. Veja [o que há nessa pasta](configuracao.md).
