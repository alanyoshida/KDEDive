# Proposal

## Why

O KDEDive traz só a skill `planejamento`. Sem conhecimento do KDE, o modelo procura o caminho a cada pedido e não sabe quando usar os comandos da mudança `add-kde-command-tool`, da qual esta depende.

## What Changes

- Três skills novas que vêm com o KDEDive:
  - `configuracoes-kde`: qual página das Configurações resolve cada pedido;
  - `janelas-kde`: ações de janela e área de trabalho, e onde mudar o comportamento das janelas;
  - `aplicativos`: achar o programa instalado para uma tarefa e, se faltar, sugerir um.
- Um catálogo curto de sugestões por tarefa dentro da skill `aplicativos`.
- O roadmap deixa de listar o item "Skills de KDE".

Fora do escopo: instalar aplicativos, comandos novos e mudanças no formato das skills.

## Capabilities

### New Capabilities

- `kde-skills`: orientações sobre o KDE e escolha de aplicativos que vêm com o programa.

### Modified Capabilities

Nenhuma.

## Impact

- **Código:** `src/config/skills.rs` e três arquivos em `src/config/skills/`.
- **Prompt:** três linhas a mais no índice de skills. O corpo só entra quando o modelo abre a skill.
- **Documentação:** `README.md` e `ROADMAP.md`.
- **Segurança:** o texto entra na conversa do modelo, então pede o agente `seguranca-critica`.
