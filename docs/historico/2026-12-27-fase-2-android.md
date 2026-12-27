# Fase 2 (Android): plano de implementação

> **Para agentes:** execução inline com superpowers:executing-plans, tarefa por tarefa.

**Objetivo:** usar um celular ou tablet Android como deck, pareado por QR code.

**Arquitetura:** `deck-server` abre um WebSocket com TLS e fala com o app pela interface `Host`. O app Android é nativo, recebe só o que precisa desenhar e devolve toques.

**Stack:** tokio, rustls, tokio-tungstenite, rcgen, mdns-sd. Kotlin, Compose, OkHttp.

## Restrições globais

- Android parado: até 120 MB (PSS) e nenhum quadro sem mudança. APK até 8 MB. Toque até a ação: p95 de até 50 ms.
- Sem aparelho pareado nem convite aberto, o PC não escuta a rede.
- Textos, caminhos e atalhos configurados nunca saem do PC.
- O protocolo não tem mensagem para enviar um comando.

## Protocolo (JSON, campo `t`)

- Do aparelho: `pair {code, name}`, `auth {id, key}`, `press {id, hold}`, `level {id, value}`, `image {hash}`.
- Do PC: `paired {id, key}`, `denied`, `config {profile}`, `level {value, muted}`, `action {state, item, error}`, `nav {to, page}`, `image {hash, data}`.
- Convite: `DECK1` + base32 de IPv4 (4 bytes), porta (2), início do SHA-256 do certificado (10) e código (5).

A página visível (`view`) só será enviada na fase 3, quando houver widgets que dependam dela.

## Tarefas

- [x] 1. `deck-server`: identidade, aparelhos, convite, conexões. Testes: parear e reconectar, código errado, código expirado, 5 tentativas, chave errada, revogação, item inexistente, nada sensível no perfil enviado
- [x] 2. `deck-app` e editor: comandos, QR code, lista de aparelhos, revogar
- [x] 3. Recursos gerados: cores, molas, ícones e fontes a partir das mesmas fontes do Windows
- [x] 4. App Android: pareamento, conexão, reconexão, deck, modo de descanso. Testes de convite, perfil e luz
- [x] 5. No tablet: parear, tocar, slider, pasta, queda e volta da conexão, revogar
- [x] 6. Medir latência, memória, quadros parado e tamanho do APK
