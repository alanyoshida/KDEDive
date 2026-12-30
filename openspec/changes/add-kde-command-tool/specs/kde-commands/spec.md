# Spec Delta

## Purpose

Permite que o agente execute ações do KDE Plasma diretamente, sem navegar pela tela, limitado a uma lista fechada e às confirmações do usuário.

## ADDED Requirements

### Requirement: Lista fechada de comandos
O sistema SHALL executar somente comandos do KDE que fazem parte da lista do próprio programa. Nenhum arquivo, configuração, skill ou resposta do modelo MUST acrescentar comandos ou argumentos fora do que cada comando aceita.

#### Scenario: Comando desconhecido
- **WHEN** o modelo pede um comando que não está na lista
- **THEN** nada é executado e o modelo recebe um erro com os comandos válidos

#### Scenario: Skill tenta ampliar a lista
- **WHEN** uma skill do usuário manda rodar um comando que não está na lista
- **THEN** o pedido é recusado como qualquer comando desconhecido

#### Scenario: Argumento fora do permitido
- **WHEN** o argumento está vazio onde é exigido, começa com `-`, tem caractere de controle, passa do limite de tamanho ou não está entre os valores aceitos
- **THEN** nada é executado e o erro diz o que é aceito

### Requirement: Abrir página das Configurações
O sistema SHALL abrir diretamente uma página das Configurações do Sistema a partir de uma lista de páginas conhecidas, sem esperar que a janela seja fechada.

#### Scenario: Página disponível
- **WHEN** o modelo pede uma página conhecida e instalada
- **THEN** a página abre e o agente segue para a próxima etapa com a janela ainda aberta

#### Scenario: Página ausente nesta máquina
- **WHEN** a página é conhecida, mas o módulo não está instalado
- **THEN** nada é aberto e o modelo recebe as páginas disponíveis

### Requirement: Página da sessão X11
O sistema SHALL abrir a versão X11 de uma página quando o Plasma oferecer uma versão própria para X11.

#### Scenario: Duas versões instaladas
- **WHEN** o modelo pede a página de comportamento das janelas e existem a versão comum e a X11
- **THEN** a versão X11 é aberta

### Requirement: Ações de janela e área de trabalho
O sistema SHALL oferecer as ações minimizar, maximizar, restaurar, encaixar à esquerda, encaixar à direita e fechar para a janela ativa, e as ações visão geral, mostrar a área de trabalho, próxima área e área anterior para a área de trabalho.

#### Scenario: Ação na janela ativa
- **WHEN** o modelo pede para maximizar e a janela ativa é a mesma da última conferência
- **THEN** essa janela é maximizada

#### Scenario: Janela ativa mudou
- **WHEN** outra janela fica ativa entre a conferência e a execução
- **THEN** a ação é recusada e nenhuma janela é alterada

#### Scenario: KWin não oferece a ação
- **WHEN** a ação não existe no KWin desta máquina
- **THEN** o modelo recebe um erro claro e nenhum sucesso é informado

#### Scenario: KWin aceita, mas nada muda
- **WHEN** o KWin aceita a ação e a tela continua igual
- **THEN** o resultado diz que a ação foi enviada sem mudança confirmada

### Requirement: Fechar janela sempre confirma
O sistema SHALL pedir confirmação do usuário antes de fechar uma janela em qualquer Modo de permissão, mostrando o título da janela, e MUST fechar somente a janela mostrada.

#### Scenario: Modo sem confirmações
- **WHEN** o Modo de permissão dispensa confirmações e o modelo pede para fechar a janela
- **THEN** o cartão aparece com o título e a janela só fecha depois da aprovação

#### Scenario: Confirmação indisponível
- **WHEN** não há como mostrar o cartão de confirmação
- **THEN** a janela não é fechada e o modelo recebe a recusa

#### Scenario: Outra janela ativa depois da aprovação
- **WHEN** a janela aprovada deixa de ser a ativa antes da execução
- **THEN** nenhuma outra janela é fechada

### Requirement: Trocar o esquema de cores segue o Modo de permissão
O sistema SHALL tratar a troca de esquema de cores como edição de rotina, sujeita à confirmação que o Modo de permissão definir para ela.

#### Scenario: Modo padrão
- **WHEN** o Modo de permissão é o padrão e o modelo pede para trocar o esquema de cores
- **THEN** o cartão de confirmação aparece com o nome do esquema

#### Scenario: Modo reduzido
- **WHEN** o Modo de permissão é o reduzido e o modelo pede para trocar o esquema de cores
- **THEN** o esquema é trocado sem cartão

### Requirement: Ações sem cartão próprio
O sistema SHALL abrir páginas das Configurações e a busca da Discover, e executar as ações de janela e de área de trabalho que não fecham janelas, sem cartão próprio de confirmação, salvo quando a execução passo a passo, a aprovação de plano ou uma regra do usuário exigir.

#### Scenario: Modo padrão
- **WHEN** o Modo de permissão é o padrão e o modelo abre uma página das Configurações
- **THEN** a página abre sem cartão

#### Scenario: Minimizar no modo padrão
- **WHEN** o Modo de permissão é o padrão e o modelo pede para minimizar a janela
- **THEN** a janela é minimizada sem cartão

#### Scenario: Confirmação de plano ligada
- **WHEN** a Confirmação de plano está ligada e não há plano aprovado
- **THEN** o comando é recusado até o usuário aprovar um plano

#### Scenario: Execução passo a passo
- **WHEN** o modo exige confirmar cada passo
- **THEN** o cartão aparece também para abrir a página

### Requirement: Aplicar esquema de cores
O sistema SHALL aplicar somente um esquema de cores instalado e SHALL conferir depois qual esquema ficou em uso.

#### Scenario: Esquema instalado
- **WHEN** o modelo pede um esquema instalado
- **THEN** ele é aplicado e o resultado informa o esquema em uso

#### Scenario: Esquema já em uso
- **WHEN** o esquema pedido já é o atual
- **THEN** o resultado é sucesso e nada muda

#### Scenario: Esquema inexistente
- **WHEN** o esquema pedido não está instalado
- **THEN** nada muda e o modelo recebe os esquemas instalados

### Requirement: Buscar na Discover sem instalar
O sistema SHALL abrir a Discover com o texto de busca pedido e MUST NOT oferecer comando que instale, atualize ou remova aplicativos.

#### Scenario: Busca por aplicativo
- **WHEN** o modelo pede para buscar "Inkscape"
- **THEN** a Discover abre com essa busca e nada é instalado pelo comando

#### Scenario: Discover ausente
- **WHEN** a Discover não está instalada
- **THEN** o modelo recebe um erro claro

### Requirement: Regras de política do usuário
O sistema SHALL aplicar a classe `kde_action` em `denied_actions` e `review_actions`, e SHALL aplicar as listas de aplicativos ao programa ou à janela que o comando atinge.

#### Scenario: Classe negada
- **WHEN** `denied_actions` contém `kde_action`
- **THEN** todo comando do KDE é recusado antes de qualquer confirmação

#### Scenario: Classe com revisão
- **WHEN** `review_actions` contém `kde_action`
- **THEN** todo comando do KDE pede confirmação, inclusive abrir páginas

#### Scenario: Aplicativo bloqueado
- **WHEN** a janela ativa pertence a um aplicativo em `denied_apps`
- **THEN** as ações de janela são recusadas

### Requirement: Comandos fora do alcance de clientes externos
O sistema SHALL recusar comandos do KDE vindos de clientes MCP e MUST NOT anunciá-los a esses clientes.

#### Scenario: Cliente MCP envia o comando
- **WHEN** um cliente MCP envia um comando do KDE em qualquer formato de ação aceito
- **THEN** o pedido é recusado e nada é executado

### Requirement: Plasma 6 obrigatório
O sistema SHALL recusar comandos do KDE fora do Plasma 6, com um motivo que permita ao modelo continuar pela tela.

#### Scenario: Outra versão ou outro ambiente
- **WHEN** a sessão não é Plasma 6
- **THEN** o comando é recusado, nada é executado e o motivo cita a versão exigida

#### Scenario: Programa do KDE ausente
- **WHEN** o programa necessário não está instalado
- **THEN** o erro diz qual programa falta

### Requirement: Tempo limite e cancelamento
O sistema SHALL encerrar com erro um comando que não responde em até 5 segundos e SHALL respeitar o cancelamento da tarefa, sem fechar janelas que já tenha aberto.

#### Scenario: Comando travado
- **WHEN** o KDE não responde dentro do limite
- **THEN** o modelo recebe um erro que avisa que o resultado é incerto

#### Scenario: Cancelamento depois de abrir a página
- **WHEN** o usuário cancela a tarefa com as Configurações já abertas
- **THEN** a janela das Configurações continua aberta

### Requirement: Modos sem execução
O sistema SHALL manter os comandos do KDE indisponíveis no modo Guia e SHALL apenas planejá-los na simulação.

#### Scenario: Modo Guia
- **WHEN** a sessão está no modo Guia
- **THEN** a ação do KDE não é oferecida ao modelo e um pedido forçado é recusado

#### Scenario: Simulação
- **WHEN** a sessão está em simulação
- **THEN** o comando é registrado como planejado e nada muda no KDE
