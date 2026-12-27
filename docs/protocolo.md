# Protocolo entre PC e aparelho

[← Voltar](../README.md)

WebSocket sobre TLS, na rede local, com mensagens JSON. O campo `t` diz o tipo. O código está em [`deck-server`](../crates/deck-server/src/lib.rs) e em [`Link.kt`](../android/app/src/main/java/app/streamdeckvirtual/deck/Link.kt).

## Pareamento

O PC cria um certificado próprio no primeiro uso. O QR code traz o texto `DECK1` seguido destes dados, em base32:

| Bytes | Conteúdo |
|---|---|
| 4 | Endereço IPv4 do PC |
| 2 | Porta. A primeira tentada é a 47811 |
| 10 | Início do SHA-256 do certificado |
| 5 | Código de uso único |

O aparelho só continua se o certificado do PC tiver aquela impressão digital. O código vale por 2 minutos, para um aparelho e por até 5 tentativas. Em troca, o aparelho recebe uma chave própria. O PC guarda apenas o hash dela.

Quando o endereço do PC muda, o aparelho o procura por mDNS, no serviço `_deckv._tcp`, e confere o mesmo certificado.

## Do aparelho para o PC

A primeira mensagem precisa ser `pair` ou `auth`, em até 5 segundos.

| `t` | Campos | Significado |
|---|---|---|
| `pair` | `code`, `name` | Primeiro uso, com o código do QR |
| `auth` | `id`, `key` | Reconexão |
| `page` | `id` | Página que está na tela |
| `press` | `id`, `hold` | Toque ou toque longo em uma tecla |
| `level` | `id`, `value` | Slider ou knob, de 0 a 1 |
| `image` | `hash` | Pede uma imagem que ainda não tem |

**Não existe mensagem para enviar um comando.** O aparelho só cita o `id` de uma tecla, e o PC executa o que está configurado nela.

## Do PC para o aparelho

| `t` | Campos | Significado |
|---|---|---|
| `paired` | `id`, `key` | Pareamento aceito |
| `denied` | | Recusado ou removido |
| `config` | `profile` | O perfil ativo, só com o necessário para desenhar |
| `state` | `items`, `full` | Estado das teclas visíveis. Sem `full`, traz só as mudanças |
| `action` | `state`, `item`, `error` | `started`, `done`, `failed` ou `cancelled` |
| `nav` | `to`, `page` | Abrir uma página ou voltar |
| `image` | `hash`, `data` | Imagem em base64. O aparelho confere o hash antes de guardar |

Textos, caminhos, atalhos e endereços configurados **nunca** são enviados. Um erro também chega sem detalhes, porque a mensagem poderia citar um caminho.

### Estado de uma tecla

| Campo | Significado |
|---|---|
| `value` | De 0 a 1: volume, CPU, memória |
| `on` | Tecla acesa |
| `text`, `sub` | Textos do widget |
| `icon` | Ícone deste momento, quando não é o configurado |
| `art` | Hash da capa do álbum |
| `left`, `run`, `up` | Milissegundos do timer, se está andando e se conta para cima |
| `off` | Indisponível, como o OBS fechado |

## Limites

| Limite | Valor |
|---|---|
| Conexões ao mesmo tempo | 16 |
| Mensagem recebida pelo PC | 64 KB |
| Silêncio antes de encerrar | 30 s. O aparelho envia ping a cada 10 s |
