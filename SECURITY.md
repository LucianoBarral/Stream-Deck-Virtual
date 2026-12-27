# Segurança e privacidade

## Relatar uma falha

Não abra uma Issue pública. Use [**Report a vulnerability**](https://github.com/LucianoBarral/Stream-Deck-Virtual/security/advisories/new), que só o responsável pelo projeto vê. Diga a versão, o que acontece e como repetir.

Só a versão mais recente recebe correções.

## Como o projeto protege você

- **Sem conta e sem nuvem.** O app não envia estatísticas. Ele só acessa a internet quando uma tecla sua pede e para procurar versões novas no GitHub, que recebe o que qualquer site recebe, como o seu endereço IP.
- **Atualizações conferidas.** O PC só instala um pacote com a assinatura do projeto. O Android só aceita um APK com a mesma assinatura do app instalado.
- **Rede local com criptografia.** A conexão usa TLS, e o aparelho confere a impressão digital do certificado do PC.
- **Pareamento curto.** O código vale por 2 minutos, para um aparelho e por até 5 tentativas.
- **Porta fechada sem uso.** Sem aparelho conectado nem convite aberto, o PC não escuta a rede.
- **O aparelho não envia comandos.** Ele só diz qual tecla foi tocada. O que ela faz fica no PC.
- **Chaves guardadas.** No Android, a chave é protegida pelo Keystore. O PC guarda só o hash dela, e a senha do OBS fica no Gerenciador de Credenciais do Windows.
- **Remover vale na hora.** Um aparelho removido no editor é desconectado.
- **Importação com aviso.** Antes de aceitar um perfil, o app lista o que as teclas dele podem fazer.

## O que depende de você

- Quem tem um aparelho conectado pode usar todas as teclas do seu deck. Remova os que não usa mais.
- Só importe perfis de quem você confia, e leia a lista de avisos.
- Não compartilhe o `identity.json` da [pasta de configuração](docs/configuracao.md).
- O instalador não tem assinatura digital. Baixe só da página de [Releases](https://github.com/LucianoBarral/Stream-Deck-Virtual/releases) e compare o SHA-256.
