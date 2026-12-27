# Problemas comuns

[← Voltar](../README.md)

### O aparelho não encontra o PC

1. Confira se os dois estão na mesma rede. Redes de visitantes costumam impedir que os aparelhos se vejam.
2. No Windows, abra **Permitir um aplicativo pelo firewall** e confira se **Stream Deck Virtual** está permitido no tipo de rede que você usa.
3. Gere um código novo: ele vale por 2 minutos e para um aparelho.
4. Uma VPN ligada no PC ou no aparelho pode atrapalhar. Desligue para testar.

### O atalho não funciona em um programa

- Se o programa foi aberto **como administrador**, o Windows bloqueia teclas enviadas por programas comuns. Abra-o normalmente.
- Alguns jogos com proteção contra trapaça ignoram teclas simuladas.
- Se for uma macro, coloque uma **Pausa** antes do atalho, para dar tempo à janela.

### O ícone de mudo do Discord está trocado

O Discord não informa quando você se muta dentro dele. **Segure a tecla** uma vez: ela manda o atalho sem trocar o ícone, e os dois voltam a combinar. Se preferir um ícone sempre certo, use a tecla **Microfone**, que muta o microfone do Windows.

### Não aparece a troca de ícone na minha tecla

A troca automática só vale para o ícone comum da função. Se você escolheu outro ícone ou uma imagem, clique em **Auto**, abaixo dos ícones, e escolha o da tecla ativa.

### A tecla do OBS está apagada

- O OBS precisa estar aberto neste PC, com o servidor WebSocket ativado.
- Confira a porta e a senha na seção **OBS** do editor.

### O brilho aparece como "Travado"

Ligue **DDC/CI** no menu do monitor, e desligue o modo jogo, eco ou contraste dinâmico. Alguns monitores e adaptadores não aceitam esse controle.

### O volume de um programa não aparece

O Windows só cria o controle quando o programa toca algum som na saída padrão. Toque algo e ele aparece.

### O deck avisou que a configuração foi recuperada

O arquivo estava com problema, e o app abriu a última cópia boa. O arquivo com problema foi preservado na mesma pasta. Veja [o arquivo de configuração](configuracao.md).

### O antivírus barrou o app

O programa ainda não tem assinatura digital, e o Microsoft Defender já marcou uma versão de teste como `Bearfoos.A!ml`. O final `!ml` indica uma suspeita do modelo automático, não um vírus conhecido.

- **Não desligue o antivírus.**
- Baixe só da página de [Releases](https://github.com/LucianoBarral/Stream-Deck-Virtual/releases/latest) e compare o código SHA-256, como explica a [instalação](instalacao.md).
- Se o código bater e o aviso continuar, [abra um relato](https://github.com/LucianoBarral/Stream-Deck-Virtual/issues/new/choose) com o nome do aviso e a versão do app. Você também pode [enviar o arquivo à Microsoft](https://www.microsoft.com/wdsi/filesubmission) para análise.
- Na dúvida, não instale. O código está aberto, e você pode [montar o seu](desenvolvimento.md).

### O app não se atualizou

- A atualização automática existe a partir da 1.4.0. Antes disso, [instale à mão](instalacao.md).
- No PC, o app espera ficar parado por 10 minutos. O editor mostra a versão em **Atualizações**.
- No Android, toque em **Atualizar para…** ao menos uma vez e permita a instalação.

### Não achei meu problema

[Abra um relato](https://github.com/LucianoBarral/Stream-Deck-Virtual/issues/new/choose) com a versão do app, a do Windows ou do Android, e o que você fez antes de acontecer.
