# Tasks

## 1. Skills

- [ ] 1.1 Confirmar que `add-kde-command-tool` está implementada; verificar que `kde_action` e `kde_query` existem no código
- [ ] 1.2 Escrever `configuracoes-kde.md` com o mapa de pedidos para páginas e o caminho pela tela; verificar que toda página citada está na tabela
- [ ] 1.3 Escrever `janelas-kde.md` com as ações, a confirmação ao fechar e as páginas de comportamento; verificar que todo comando citado existe
- [ ] 1.4 Escrever `aplicativos.md` com busca, escolha, catálogo e Discover; verificar que cobre cada cenário da spec
- [ ] 1.5 Incluir as três em `BUNDLED` com testes de nomes citados, tamanho, descrição e substituição pelo usuário; verificar com `scripts/testar.sh` filtrado para as skills

## 2. Documentação

- [ ] 2.1 Atualizar no `README.md` a lista de skills incluídas, com um exemplo de pedido para cada; verificar que os nomes batem com os arquivos
- [ ] 2.2 Retirar "Skills de KDE" dos próximos itens do `ROADMAP.md`; verificar que o item 2 continua fazendo sentido sozinho

## 3. Integração

- [ ] 3.1 Rodar `scripts/testar.sh` completo; verificar que tudo passa
- [ ] 3.2 Passar pelos agentes `testes`, `conferencia-proposta`, `seguranca`, `seguranca-critica` e `revisor`; verificar que não resta achado grave
- [ ] 3.3 Testar com o usuário e um modelo real: abrir uma configuração, mexer em janelas, criar imagem com um e com dois programas instalados, tarefa sem programa instalado e recusa no cartão; verificar o aceite antes do commit
