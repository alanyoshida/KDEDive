# KDEDive: instruções para agentes

Assistente de voz que controla o desktop, só para KDE Plasma em **X11**.
Fork do DeskDive, em Rust.

## Testar

Use sempre o script. Ele roda em paralelo (cerca de 2 minutos) e isola cada
teste da sua tela, da sua configuração e da rede.

```bash
scripts/testar.sh
scripts/testar.sh -E 'binary(=hud_overlay_suite)'   # só uma parte
```

- Não use `cargo test`: os testes disputam a trava da conta e falham em falso.
- Durante o desenvolvimento, rode só o que foi afetado. Antes de um commit,
  rode tudo.
- Os testes `gate_` de `surface_loopback_suite` medem prazos curtos e rodam
  sozinhos. Se um teste de tempo falhar uma vez, rode-o isolado antes de mexer.

## Compilar e instalar

```bash
scripts/instalar-rapido.sh
```

Compilação incremental: cerca de 20 s após uma mudança pequena. Não feche um
KDEDive que o usuário esteja usando sem perguntar.

## Ao mudar o código

- Texto novo da interface: chave em `src/i18n/mod.rs`, traduções nas duas
  tabelas de `src/i18n/catalog.rs` e a contagem no teste do `mod.rs`.
- Item novo no menu: `src/overlay/panel/`, na seção que combina com ele. A
  altura do menu é verificada em `tests/hud_overlay_suite.rs`.
- Documente para o usuário no `README.md`.

## Commit e envio

- Faça commit só depois que o usuário testar e aprovar.
- Pergunte antes de cada envio para o GitHub.

## Etapas e agentes no Claude Code

- Etapas, digitadas por você: `/descobrir` (Fable), `/propor` (Opus),
  `/implementar` (Sonnet). Usam o OpenSpec, em `openspec/`.
- Depois de implementar, em ordem: `testes` (Sonnet), `conferencia-proposta`
  (Sonnet), `seguranca` (Opus), `revisor` (Opus).
- `seguranca-critica` (Fable) só quando a mudança toca confirmações, entrada no
  desktop, campos protegidos, credenciais, IPC/MCP ou o system prompt.
