# Confirmação de plano Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** O agente apresenta um plano antes de pedidos com várias etapas, e um item de menu decide se ele espera aprovação.

**Architecture:** Uma ferramenta `present_plan` do modelo vira `Update::Plan`. O owner mostra o texto (desligado) ou usa o cartão de confirmação existente (ligado).

**Tech Stack:** Rust 2024, tiny-skia, cargo nextest.

**Spec:** `docs/superpowers/specs/2026-12-27-confirmacao-de-plano-design.md`

## Global Constraints

- Somente Plasma X11.
- `control.confirm_plan`, padrão `false`.
- `Enter`/`Esc` com as mesmas proteções do cartão de permissão.
- Aprovar o plano não libera outras permissões.
- Testes com `cargo nextest run`, sem acesso à tela do usuário.

## Review Focus

- Ação enviada no mesmo lote que o plano: não pode executar antes da aprovação.
- Tela mudando enquanto o plano é lido (relógio): a aprovação continua valendo.
- Plano vazio, com uma etapa só ou longo demais: recusado com mensagem ao modelo.
- Etapa com texto enorme ou quebras de linha: o cartão continua legível.
- Ligar ou desligar o modo com um cartão aberto: o cartão atual não muda.

---

### Task 1: Ferramenta do modelo

**Files:** `src/control/mod.rs` (`Update::Plan { steps: Vec<String> }`), `src/control/validation.rs`, `src/control/gate.rs` (`effect` = `ReadOnly`), `src/models/brain/tools.rs`, `src/models/brain/mod.rs` (instrução).

**Produces:** ferramenta `present_plan` com `steps`: 2 a 8 textos de até 200 caracteres.

- [ ] Teste em `tools.rs`: 3 etapas viram `Update::Plan`; 1 etapa, 9 etapas e texto vazio são recusados.
- [ ] Implementar e rodar.

### Task 2: Owner e cartão

**Files:** `src/control/owner.rs`, `src/control/owner/review.rs`, `src/overlay/mod.rs` (`ReviewAction::Plan { steps: Vec<String> }`), `src/overlay/layout.rs`, `src/config/mod.rs`, `src/i18n/*`, `tests/control_suite.rs`.

**Produces:** `ControlConfig::confirm_plan: bool`.

- [ ] Testes em `control_suite.rs`: ligado, o estado fica `Reviewing` e nada é aplicado até aprovar; ligado, cancelar pausa; desligado, a resposta volta sem cartão.
- [ ] Implementar e rodar. A reconferência da tela não se aplica ao plano.

### Task 3: Menu e persistência

**Files:** `src/overlay/panel/{mod,render}.rs`, `src/overlay/native/chrome.rs`, `src/daemon/server.rs`, `src/control/{mod,owner}.rs`, `src/config/persist.rs`, `README.md`.

**Produces:** `PanelAction::SetPlanConfirm(bool)`, `ControlHandle::set_plan_confirm(bool)`, `save_confirm_plan(path, bool)`.

- [ ] Teste em `persist.rs`: `save_confirm_plan` grava `control.confirm_plan`.
- [ ] Implementar a linha "Confirmação de plano" abaixo de "Confirmação de fala".
- [ ] Rodar a suíte inteira, compilar e instalar. Commit só depois do teste do usuário.
