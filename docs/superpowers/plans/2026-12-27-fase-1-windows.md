# Fase 1 (Windows): plano de implementação

> **Para agentes:** execução inline com superpowers:executing-plans, tarefa por tarefa.

**Objetivo:** app Windows utilizável, com bandeja, editor, deck flutuante animado e ações básicas.

**Arquitetura:** `deck-core` guarda modelo, persistência e execução sem depender do Windows. `deck-windows` implementa a interface `Executor`. `deck-app` liga tudo à bandeja e às janelas Tauri, que só existem enquanto estão em uso.

**Stack:** Rust, Tauri 2 estável (não a 3 alpha), Svelte 5, Vite 8, crate `windows`.

Como a execução é imediata e nesta mesma sessão, o plano fixa interfaces e verificações, e o código fica só nos arquivos. Não há passos de commit, porque a pasta não é um repositório git.

## Restrições globais

- PC na bandeja: até 25 MB de memória privada, CPU média abaixo de 0,5%.
- Editor aberto, somando WebView2: até 250 MB. Instalador: até 10 MB.
- Sem consulta periódica, blur em tempo real ou animação contínua.
- Fechar o editor destrói a janela. O deck escondido é destruído após 60 s.
- Ficam para as próximas fases: Android, rede, OBS, widgets, volume por app e perfis automáticos.

## Tarefa 1: núcleo

**Arquivos:** `crates/deck-core/src/{lib,model,store,engine}.rs`

**Produz:**
- `Config::validate(&self) -> Result<(), String>`, `Config::item(&self, id) -> Option<&Item>`
- `Profile::risks(&self) -> Vec<String>`, `Profile::with_new_ids(self, prefix) -> Profile`
- `Store::new(dir)`, `Store::load() -> Loaded { config, notice }`, `Store::save(&Config) -> Result<(), String>`
- `trait Executor { open, hotkey, text, media, volume }`
- `Engine::press(surface, item_id, steps, sink)`, que emite `Event::{Started, Done, Failed, Cancelled, Nav}`

- [x] Testes: sobreposição, item fora da grade, pasta sem destino, cor inválida, ids repetidos
- [x] Testes: ida e volta no disco, arquivo corrompido usa o backup e é preservado
- [x] Testes: ordem das etapas, erro interrompe, segundo toque cancela macro, ação simples não cancela
- [x] `cargo test -p deck-core` verde

## Tarefa 2: ações do Windows

**Arquivos:** `crates/deck-windows/src/{lib,input,launch,audio}.rs`

**Produz:** `WindowsExecutor::new(on_level)`, `parse_hotkey(&str) -> Result<Vec<u16>, String>`, `Audio::{get, set}`.

- [x] Testes: leitura de atalhos válidos e inválidos
- [x] Teste manual (`#[ignore]`): volume muda, evento chega e o valor original é restaurado
- [x] `cargo test -p deck-windows` verde

## Tarefa 3: app

**Arquivos:** `crates/deck-app/{Cargo.toml,build.rs,tauri.conf.json,capabilities/default.json}`, `crates/deck-app/src/{main,windows,commands}.rs`

**Produz os comandos:** `get_state`, `save_config`, `press`, `set_level`, `pick_target`, `store_image`, `get_image`, `export_profile`, `preview_import`, `confirm_import`, `hide_deck`, `show_deck`.
**Produz os eventos:** `config`, `level`, `action`, `nav`.

- [x] O deck flutuante não pode roubar o foco, senão o atalho cai no próprio deck
- [x] Compila, abre na bandeja e a segunda execução abre o editor

## Tarefa 4: interface

**Arquivos:** `ui/`, com `tokens.json` como fonte única dos valores visuais.

- [x] Deck: toque com mola, luz nas vizinhas, toque longo, pasta abrindo da tecla, slider e knob
- [x] Editor: arrastar, redimensionar, desfazer, refazer, páginas, perfis, imagem, importar e exportar
- [x] Redução de movimento e uso por teclado

## Tarefa 5: verificação no app real

- [x] Dirigir o app real pela porta de depuração do WebView2 e capturar telas
- [x] Enviar atalho e texto a outro programa e observar o efeito
- [x] `scripts/medir-consumo.ps1`: bandeja, deck, editor e memória após fechar
- [x] Gerar o instalador e medir o tamanho
