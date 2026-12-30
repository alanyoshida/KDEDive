# Design

## Context

Motivação em `proposal.md`. O que condiciona o desenho hoje:

- `Update` (`src/control/mod.rs`) é o tipo de todo pedido do modelo. `effect` (`gate.rs`) não tem curinga: um tipo novo obriga a classificar. Já `risk_band` (`gate.rs`) e o avaliador local (`models/decider/local.rs`) terminam em `_ => None` e `_ => false`: **um tipo novo passaria sem confirmação e sem aviso do compilador**.
- `native::run_command` descarta a saída, espera o programa terminar e usa `kill_on_drop`. Serve para `gtk-launch`, não para abrir as Configurações nem para ler dados.
- A política exige a identidade de um aplicativo quando há regras de aplicativos (`PolicyRequest::app`).
- `owner.submit` já responde `Update::Skill` sem passar por execução; as consultas seguem esse caminho, mas fora da thread do Owner.
- O MCP só aceita `Ready`, `SemanticAction` e `Block`.

## Goals / Non-Goals

**Goals:**

- Uma única tabela no código define nome, argumento, risco, alvo e execução de cada comando.
- Esquecer o risco de um comando novo é erro de compilação.
- Reaproveitar admissão, plano, política e cartão atuais, sem caminho paralelo.

**Non-Goals:**

- Tornar a lista configurável.
- Trocar os lançadores que já existem (`gtk-launch`, `xdg-open`).
- Uso em `action_block`, em apelidos de voz ou por MCP.

## Decisions

### 1. Duas ferramentas: `kde_action` e `kde_query`

Viram `Update::KdeAction` e `Update::KdeQuery`, com efeitos `DesktopInput` e `ReadOnly`. Com isso, plano, autoridade e simulação já valem para a ação, e a consulta passa sem confirmação.

*Alternativas:* um `intent` novo em `semantic_action` ficaria acessível por MCP e misturaria o risco com texto livre. Uma ferramenta por comando aumentaria o prompt a cada adição.

### 2. Comandos como `enum`, não como texto

O nome é convertido em `enum` na entrada. A função de risco faz `match` sem curinga:

| Comando | Argumento | Risco | Alvo na política |
|---|---|---|---|
| `open_settings` | página conhecida | nenhum | `systemsettings` |
| `window_minimize`, `window_maximize`, `window_restore`, `window_tile_left`, `window_tile_right` | — | nenhum | janela ativa |
| `window_close` | — | sempre confirma | janela ativa |
| `overview`, `show_desktop`, `desktop_next`, `desktop_previous` | — | nenhum | janela ativa |
| `set_color_scheme` | esquema instalado | `RoutineEdit` | `systemsettings` |
| `search_store` | texto de até 64 caracteres | nenhum | `org.kde.discover` |

`risk_band` e o avaliador local ganham braços explícitos para os dois tipos novos.

### 3. `window_close` usa a confirmação obrigatória

`RiskBand::HighImpact` não basta: o modo sem confirmações o dispensa. O comando entra em `mandatory_review`, na admissão, junto da execução passo a passo. Sem cartão disponível, a admissão já recusa.

### 4. Fechar pelo identificador da janela; o resto pelo KGlobalAccel

- **Fechar:** `wmctrl -i -c <id>`, com o identificador fixado na conferência. Mesmo que o foco mude no último instante, outra janela não é fechada. O `wmctrl` já é dependência.
- **Demais ações:** `invokeShortcut` do componente `kwin` do KGlobalAccel, com o nome fixo na tabela. Os oito nomes, conferidos no Plasma do usuário: `Window Minimize`, `Window Maximize`, `Window Quick Tile Left`, `Window Quick Tile Right`, `Overview`, `Show Desktop`, `Switch to Next Desktop` e `Switch to Previous Desktop`. Antes de chamar, `shortcutNames` confirma que o nome existe. Isso não prova que a ação responde: a lista real mistura nomes que parecem ser de sessões X11 e Wayland. Por isso o resultado é "enviado", e o sucesso depende da comparação de telas. Só o componente `kwin` é usado, já que outros podem conter ações de sessão.
- Entre a última conferência de foco e o `invokeShortcut` resta uma janela de corrida curta. Aceitamos por serem ações reversíveis.

*Alternativa:* simular as teclas do atalho depende do que o usuário configurou.

### 5. D-Bus pelo `zbus`, sem `qdbus6`

O `zbus` já é dependência opcional, dá tempo limite e evita o nome do `qdbus`, que varia entre distribuições. Compilado sem os recursos que trazem o `zbus`, essas ações respondem "indisponível".

### 6. Dois modos de rodar programas

- **Curto** (`plasma-apply-colorscheme`, `kcmshell6`, `wmctrl`): saída capturada até 64 KB, limite de 5 s e encerrado ao cancelar.
- **Janela** (`systemsettings`, `plasma-discover`): sessão própria, entrada e saídas nulas, sem `kill_on_drop`. É sucesso se o programa ainda roda após 500 ms ou terminou com código 0, que é o caso de uma instância já aberta.

Todos recebem os argumentos separados, nunca por shell.

A lista de esquemas sai traduzida ("esquema de cores atual"), então a leitura não depende do idioma: cada item é uma linha com `*`, e o atual é o único com texto entre parênteses no fim. Se houver zero ou mais de um atual, a consulta lista os esquemas sem indicar o atual, e a troca não é dada como confirmada.

Da Discover usamos só `--search`. `--headless-update` e `--local-filename` atualizam ou instalam e ficam de fora.

### 7. Páginas por nome amigável

A tabela liga nomes estáveis aos módulos `kcm_*`. O modelo não precisa conhecer módulos, e uma mudança do KDE se corrige em um lugar. Os módulos presentes vêm de `kcmshell6 --list`, guardados durante a sessão; só o nome antes do primeiro espaço é lido, porque a descrição é traduzida.

Todos os módulos abaixo existem no Plasma do usuário (conferido em 2026-12-29):

| Página | Módulo | Página | Módulo |
|---|---|---|---|
| `window_behavior` | `kcm_kwinoptions` † | `sound` | `kcm_pulseaudio` |
| `window_rules` | `kcm_kwinrules` † | `notifications` | `kcm_notifications` |
| `window_decorations` | `kcm_kwindecoration` † | `mouse` | `kcm_mouse` |
| `task_switcher` | `kcm_kwintabbox` † | `touchpad` | `kcm_touchpad` |
| `desktop_effects` | `kcm_kwin_effects` † | `keyboard` | `kcm_keyboard` |
| `virtual_desktops` | `kcm_kwin_virtualdesktops` † | `shortcuts` | `kcm_keys` |
| `screen_edges` | `kcm_kwinscreenedges` † | `bluetooth` | `kcm_bluetooth` |
| `animations` | `kcm_animations` † | `network` | `kcm_networkmanagement` |
| `global_theme` | `kcm_lookandfeel` | `power` | `kcm_powerdevilprofilesconfig` |
| `colors` | `kcm_colors` | `screen_lock` | `kcm_screenlocker` |
| `icons` | `kcm_icons` | `default_apps` | `kcm_componentchooser` |
| `fonts` | `kcm_fonts` | `file_associations` | `kcm_filetypes` |
| `cursor` | `kcm_cursortheme` | `autostart` | `kcm_autostart` |
| `wallpaper` | `kcm_wallpaper` | `region_language` | `kcm_regionandlang` |
| `display` | `kcm_kscreen` | `date_time` | `kcm_clock` |
| `night_light` | `kcm_nightlight` | `printers` | `kcm_printer_manager` |
| `accessibility` | `kcm_access` | `users` | `kcm_users` |

† Tem uma variante `_x11`. Como o KDEDive só roda em X11, ela é usada quando existe; senão, vale o nome comum. A página sem o sufixo pode ser a da sessão Wayland e não ter efeito aqui.

### 8. Busca de aplicativos em `src/desktop/xdg.rs`

Reaproveita os diretórios, a precedência e o filtro de ocultos de `resolve_app_id`, de modo que todo identificador devolvido seja aceito por `launch_app`. Roda em `spawn_blocking`.

`excluded_apps` usa a classe da janela, que pode diferir do identificador do atalho. O filtro compara a regra com o identificador, `StartupWMClass` e o nome; na dúvida, omite.

### 9. Verificação e progresso

`set_color_scheme` relê o esquema em uso; confirmado, conta como progresso mesmo que a tela mude pouco. As demais seguem a comparação de telas atual. O bloqueio da quarta ação idêntica continua valendo para todas.

### 10. Detecção do Plasma 6

`XDG_CURRENT_DESKTOP` contém `KDE` e `KDE_SESSION_VERSION` é `6`. A conferência é feita ao executar, não ao montar as ferramentas, para que o erro explique o motivo.

## Risks / Trade-offs

- [Módulos e atalhos foram conferidos em uma máquina só] → páginas ausentes não são oferecidas, e um atalho ausente dá erro claro.
- [Ações de janela reversíveis passam sem cartão no modo padrão] → decisão do usuário: dá para desfazer, e fechar sempre confirma. Quem quiser cartão usa `review_actions = ["kde_action"]`.
- [O formato de `--list-schemes` pode mudar] → sem nenhum item legível, o comando falha com erro, sem adivinhar.
- [Um avaliador externo pode não conhecer `kde_action`] → ele nega por segurança; o README avisa.
- [Nomes de aplicativos são texto de terceiros] → limite de tamanho, sem caracteres de controle e nenhum poder sobre confirmações.
- [Os testes não têm Plasma] → programas falsos no `PATH` e um D-Bus privado nos testes, mais um roteiro manual no Plasma real.

## Migration Plan

Nada a migrar: as configurações atuais continuam válidas. Para desligar o recurso, `denied_actions = ["kde_action"]`. Para reverter, basta voltar à versão anterior; uma configuração que use `kde_action` precisa ter essa entrada removida antes.
