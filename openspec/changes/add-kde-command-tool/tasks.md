# Tasks

## 1. Base da lista fechada

- [x] 1.1 Obter do Plasma do usuário a saída de `kcmshell6 --list`, `shortcutNames` do componente `kwin`, `plasma-apply-colorscheme --list-schemes`, `plasma-discover --help` e `systemsettings --help`; verificar que cada módulo, atalho e opção da tabela aparece nela e retirar os que não aparecerem
- [x] 1.2 Criar o módulo do KDE com os `enum` de comandos e consultas, a tabela de páginas do desenho (com a variante X11) e a validação de argumentos; verificar com testes de nome desconhecido, vazio, `-` inicial, caractere de controle e tamanho
- [x] 1.3 Implementar a detecção do Plasma 6; verificar com testes para Plasma 5, outro ambiente e variáveis ausentes

## 2. Tipos, risco e política

- [x] 2.1 Criar `Update::KdeAction` e `Update::KdeQuery` com validação e efeito; verificar que a ação sem plano aprovado é recusada e a consulta é aceita
- [x] 2.2 Declarar o risco por comando em `risk_band` e no avaliador local, sem curinga sobre os comandos; verificar com um teste que percorre todos os comandos e compara com a tabela do desenho
- [ ] 2.3 Tornar `window_close` sempre confirmado; verificar com testes nos três Modos de permissão e sem cartão disponível
- [x] 2.4 Acrescentar a classe `kde_action` à política, com o alvo de cada comando, e documentá-la em `docs/configuration.md`; verificar com testes de `denied_actions`, `review_actions`, `denied_apps` e `allowed_apps`
- [x] 2.5 Recusar os dois tipos vindos de MCP; verificar em `mcp_suite` com cada formato de envio e que o esquema anunciado não mudou

## 3. Execução

- [x] 3.1 Implementar os dois modos de rodar programas; verificar com programas falsos: saída grande, travamento, código de erro, ausência e janela que sobrevive ao cancelamento
- [x] 3.2 Implementar `open_settings` e `search_store`; verificar com programas falsos os argumentos exatos e a página ausente
- [x] 3.3 Implementar as ações do KWin pelo D-Bus; verificar em um D-Bus privado de teste o nome chamado, o nome inexistente e a falta de resposta
- [x] 3.4 Implementar `window_close` pelo identificador fixado; verificar que uma troca de foco após a aprovação não fecha outra janela
- [x] 3.5 Implementar `set_color_scheme` com releitura; verificar esquema novo, atual, inexistente, saída em português e saída ilegível

## 4. Consultas

- [x] 4.1 Implementar a busca de aplicativos em `src/desktop/xdg.rs`; verificar com testes de categoria, idioma, precedência, ocultos, limite e texto malicioso, e que todo identificador devolvido é aceito por `launch_app`
- [x] 4.2 Aplicar `denied_apps`, `excluded_apps` e `allowed_apps` à busca; verificar que o bloqueado some também da contagem
- [x] 4.3 Implementar as consultas de páginas e esquemas; verificar com programas falsos
- [ ] 4.4 Devolver o resultado das consultas ao modelo sem bloquear o Owner; verificar o formato e o cancelamento durante a leitura

## 5. Modelo e interface

- [ ] 5.1 Descrever `kde_action` e `kde_query` em `src/models/brain/tools.rs`, fora do modo Guia; verificar o esquema em todos os provedores de `models_brain_suite` e os erros com valores válidos
- [ ] 5.2 Mostrar o comando, o argumento e o título da janela no cartão de confirmação, com textos em `src/i18n/`; verificar o cartão em `hud_overlay_suite` e a contagem de chaves
- [x] 5.3 Registrar os comandos no histórico e na gravação de depuração; verificar que o resultado da busca de aplicativos não vai para os logs
- [x] 5.4 Documentar no `README.md` os comandos, as confirmações, o que vai para o provedor e como desligar; verificar cada exemplo contra a tabela

## 6. Integração

- [x] 6.1 Rodar `scripts/testar.sh` completo; verificar que tudo passa
- [x] 6.2 Passar pelos agentes `testes`, `conferencia-proposta`, `seguranca`, `seguranca-critica` e `revisor`; verificar que não resta achado grave (o papel do agente `testes` foi feito rodando `scripts/testar.sh` direto)
- [ ] 6.3 Testar com o usuário no Plasma 6 real: uma página, cada ação de janela, fechar com e sem aprovação, esquema de cores, Discover e busca de aplicativos; verificar o aceite antes do commit
- [x] 3.6 Acrescentar `window_restore`; `window_maximize` e `window_restore` pedem o estado pelo `wmctrl` na janela fixada, pois o atalho do KWin alterna
