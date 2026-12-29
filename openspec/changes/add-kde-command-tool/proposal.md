# Proposal

## Why

Para mudar algo no KDE, o agente navega e clica pela tela, o que é lento e falha quando não acha o caminho. As skills de KDE só ajudam se houver uma forma direta de agir, e hoje elas são apenas texto. O agente também não sabe quais aplicativos estão instalados e precisa adivinhar nomes.

## What Changes

- O modelo ganha uma ação para rodar comandos do KDE de uma **lista fechada, definida no código**:
  - abrir uma página das Configurações do Sistema;
  - agir na janela ativa e na área de trabalho (minimizar, maximizar, encaixar, fechar, visão geral, mostrar a área de trabalho, trocar de área);
  - aplicar um esquema de cores;
  - abrir a Discover com uma busca.
- O modelo ganha uma consulta, também fechada: páginas disponíveis, esquemas de cores (e qual está em uso) e busca nos aplicativos instalados.
- Cada comando declara o próprio risco. Fechar janela sempre pede confirmação, trocar o esquema de cores segue o Modo de permissão e os demais passam direto.
- `denied_actions` e `review_actions` aceitam a classe nova `kde_action`.
- Clientes MCP não têm acesso à ação nem à consulta.
- Exige Plasma 6. Só a busca de aplicativos funciona sem ele.

Fora do escopo: volume, Luz noturna, Não perturbe, escrita livre de configuração (`kwriteconfig6`), encerrar sessão, desligar, instalar aplicativos e as skills (mudança `add-kde-skills`).

## Capabilities

### New Capabilities

- `kde-commands`: ações do KDE em lista fechada, com seus riscos, confirmações e limites.
- `kde-queries`: leituras do estado do KDE e dos aplicativos instalados que o modelo pode pedir.

### Modified Capabilities

Nenhuma. `openspec/specs/` ainda está vazio.

## Impact

- **Código:** `src/control/` (tipos, validação, risco, admissão, política, execução), `src/models/brain/tools.rs`, `src/models/decider/local.rs`, `src/desktop/xdg.rs`, `src/overlay/` (cartão de confirmação), `src/i18n/` e um módulo novo para o KDE.
- **Privacidade:** o resultado de cada consulta vai para o provedor do modelo.
- **Programas usados:** `systemsettings`, `plasma-apply-colorscheme`, `plasma-discover` e `wmctrl`, além do D-Bus da sessão. Nenhuma dependência Rust nova.
- **Avaliador externo de política:** passa a receber a classe `kde_action`.
- **Documentação:** `README.md` e `docs/configuration.md`.
- **Segurança:** toca confirmações e execução no desktop, então pede o agente `seguranca-critica`.
