# Arquivo de configuração

[← Voltar](../README.md)

Tudo fica em `%APPDATA%\app.streamdeckvirtual.desktop`:

| Arquivo | Conteúdo |
|---|---|
| `config.json` | Perfis, páginas, teclas e atalho do deck |
| `config.bak.json` | A última versão boa, usada se a principal se corromper |
| `contadores.json` | Valores dos widgets de contador |
| `images\` | Suas imagens, com o hash como nome |
| `devices.json` | Aparelhos conectados, com o hash da chave de cada um |
| `identity.json` | Certificado do PC e a chave privada dele. **Não compartilhe** |

A senha do OBS não está aqui: ela fica no Gerenciador de Credenciais do Windows.

> Para fazer uma cópia do seu deck, use **Exportar** no editor. Se for editar o `config.json` à mão, **feche o app antes**, porque ele grava por cima. Um arquivo inválido é recusado na abertura.

## Exemplo

```json
{
  "version": 3,
  "activeProfile": "main",
  "hotkey": "Ctrl+Alt+D",
  "profileLocked": false,
  "obs": { "enabled": false, "port": 4455 },
  "profiles": [
    {
      "id": "main",
      "name": "Principal",
      "home": "inicio",
      "apps": [],
      "strip": true,
      "dials": [],
      "pages": [
        {
          "id": "inicio",
          "name": "Início",
          "cols": 5,
          "rows": 3,
          "items": [
            {
              "id": "mic",
              "x": 0, "y": 0, "w": 1, "h": 1,
              "label": "Microfone",
              "icon": "mic",
              "iconOn": "mic-off",
              "color": "#e5383b",
              "kind": {
                "type": "button",
                "tap": [{ "do": "mic", "op": "toggleMute" }],
                "hold": []
              }
            }
          ]
        }
      ]
    }
  ]
}
```

## Tecla

| Campo | Significado |
|---|---|
| `x`, `y`, `w`, `h` | Lugar e tamanho na grade, a partir de 0. Teclas não podem se sobrepor nem sair dela |
| `icon` | Nome de um ícone do [Lucide](https://lucide.dev/icons) incluído no app, ou `img:` e o hash de uma imagem |
| `icons` | Até 3 ícones a mais |
| `iconOn` | Ícone da tecla ativa. Sem ele, a troca é automática |
| `color` | Cor no formato `#rrggbb` |
| `kind.type` | `button`, `folder`, `slider`, `knob` ou `widget` |

| Tipo | Campos |
|---|---|
| `button` | `tap`, `hold` e `alt` (segundo toque), cada um com uma lista de ações |
| `folder` | `page` |
| `slider`, `knob` | `target`: `masterVolume`, `mic`, `brightness`, `{"app": "spotify.exe"}` ou `{"obs": "Nome da fonte"}` |
| `widget` | `show` (`clock`, `analog`, `timer`, `stopwatch`, `counter`, `nowPlaying`, `cpu`, `gpu`, `ram`, `net`, `disk`, `battery`) e `minutes`, para o timer |

As ações e seus campos estão em `Step`, no arquivo [`model.rs`](../crates/deck-core/src/model.rs).

## Versões

O campo `version` permite abrir arquivos antigos: o app os atualiza ao carregar. A versão atual é a 3.
