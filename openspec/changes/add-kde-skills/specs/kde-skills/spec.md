# Spec Delta

## Purpose

Dá ao agente conhecimento pronto sobre o KDE Plasma e sobre a escolha de aplicativos, para ele ir direto ao caminho certo.

## ADDED Requirements

### Requirement: Skills de KDE incluídas
O sistema SHALL trazer as skills `configuracoes-kde`, `janelas-kde` e `aplicativos`, disponíveis sem configuração. Uma skill do usuário com o mesmo nome SHALL substituir a incluída.

#### Scenario: Instalação nova
- **WHEN** o usuário não criou nenhuma skill
- **THEN** o modelo vê as três skills novas e a `planejamento`

#### Scenario: Skill do usuário com o mesmo nome
- **WHEN** o usuário cria uma skill chamada `aplicativos`
- **THEN** só a do usuário é oferecida com esse nome

### Requirement: Conteúdo coerente com os comandos
Cada skill incluída SHALL citar somente comandos, consultas e páginas que existem no programa e SHALL caber inteira no limite de tamanho das skills.

#### Scenario: Página citada
- **WHEN** a skill `configuracoes-kde` indica uma página
- **THEN** essa página faz parte da lista aceita pelo comando que abre páginas

#### Scenario: Skill grande demais
- **WHEN** o texto de uma skill incluída passa do limite
- **THEN** a verificação automática do projeto falha

### Requirement: Caminho alternativo pela tela
As skills de KDE SHALL orientar o agente a usar primeiro o comando direto e, se ele for recusado por indisponibilidade, a seguir pela tela. Uma recusa do usuário ou da política MUST NOT ser contornada pela tela.

#### Scenario: Comando indisponível
- **WHEN** o comando falha porque um programa do KDE não está instalado
- **THEN** a orientação é continuar pela tela

#### Scenario: Usuário recusa
- **WHEN** o usuário recusa o cartão de confirmação
- **THEN** a orientação é parar e avisar, sem repetir a mudança por cliques

### Requirement: Escolha do aplicativo instalado
A skill `aplicativos` SHALL orientar o agente a buscar os instalados antes de escolher, a abrir direto quando só um servir e a perguntar quando mais de um servir.

#### Scenario: Um só serve
- **WHEN** o usuário pede para criar uma imagem e só o GIMP está instalado para isso
- **THEN** a orientação é abrir o GIMP sem perguntar

#### Scenario: Mais de um serve
- **WHEN** o GIMP e o Inkscape estão instalados e o pedido não indica qual
- **THEN** a orientação é perguntar qual usar

#### Scenario: Usuário citou o aplicativo
- **WHEN** o usuário diz qual aplicativo quer e ele está instalado
- **THEN** a orientação é abrir esse, sem perguntar

### Requirement: Sugestão de aplicativo não instalado
Quando nenhum instalado servir, a skill `aplicativos` SHALL orientar o agente a sugerir até dois do catálogo, dizendo que não estão instalados, e a abrir a Discover só se o usuário aceitar. A skill MUST NOT orientar a instalação por conta do agente.

#### Scenario: Nenhum instalado serve
- **WHEN** o usuário pede para editar um vídeo e nenhum editor está instalado
- **THEN** a orientação é sugerir uma opção e perguntar se deve abrir a busca na Discover

#### Scenario: Usuário aceita
- **WHEN** o usuário aceita a sugestão
- **THEN** a orientação é abrir a busca na Discover e deixar a instalação com o usuário

#### Scenario: Aplicativo bloqueado não aparece na busca
- **WHEN** um aplicativo do catálogo não aparece na busca
- **THEN** a orientação é dizer que ele não foi encontrado, sem afirmar que não existe na máquina
