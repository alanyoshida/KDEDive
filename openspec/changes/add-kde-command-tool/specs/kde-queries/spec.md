# Spec Delta

## Purpose

Permite que o agente leia, sob demanda, dados do KDE e dos aplicativos instalados para escolher o caminho certo sem procurar na tela.

## ADDED Requirements

### Requirement: Consultas fechadas e sem efeito
O sistema SHALL oferecer somente as consultas de páginas das Configurações, esquemas de cores e aplicativos instalados. Uma consulta MUST NOT mudar o desktop e SHALL dispensar confirmação e plano aprovado.

#### Scenario: Consulta antes do plano
- **WHEN** a Confirmação de plano está ligada, sem plano aprovado, e o modelo consulta os aplicativos
- **THEN** a consulta é respondida e nada muda na tela

#### Scenario: Consulta desconhecida
- **WHEN** o modelo pede uma consulta fora da lista
- **THEN** ele recebe um erro com as consultas válidas

### Requirement: Páginas disponíveis
O sistema SHALL listar as páginas conhecidas das Configurações que estão instaladas nesta máquina.

#### Scenario: Módulo ausente
- **WHEN** uma página conhecida não está instalada
- **THEN** ela não aparece na resposta

### Requirement: Esquemas de cores
O sistema SHALL listar os esquemas de cores instalados e indicar qual está em uso.

#### Scenario: Pergunta sobre o tema atual
- **WHEN** o usuário pergunta qual esquema de cores está usando
- **THEN** o modelo recebe o nome do esquema em uso e consegue responder

#### Scenario: Sistema em outro idioma
- **WHEN** o Plasma está em português
- **THEN** os esquemas e o que está em uso são reconhecidos do mesmo jeito

### Requirement: Busca de aplicativos instalados
O sistema SHALL buscar aplicativos instalados por palavra, comparando nome, nome genérico, palavras-chave e categorias, em qualquer idioma presente no atalho e sem diferenciar maiúsculas.

#### Scenario: Busca por categoria
- **WHEN** o modelo busca "Graphics" e o GIMP e o Inkscape estão instalados
- **THEN** os dois aparecem com identificador, nome e categorias

#### Scenario: Abrir o resultado
- **WHEN** o modelo usa o identificador devolvido para abrir o aplicativo
- **THEN** o aplicativo correspondente abre

#### Scenario: Nada encontrado
- **WHEN** nenhum aplicativo combina
- **THEN** a resposta é uma lista vazia, sem erro

#### Scenario: Busca vazia
- **WHEN** o modelo busca sem informar palavra
- **THEN** a consulta é recusada e a lista completa não é enviada

#### Scenario: Atalho oculto
- **WHEN** um atalho está oculto ou não se destina ao ambiente atual
- **THEN** ele não aparece na resposta

### Requirement: Privacidade da busca
O sistema SHALL enviar ao modelo somente identificador, nome e categorias dos aplicativos encontrados e MUST omitir os que o usuário bloqueou.

#### Scenario: Aplicativo bloqueado
- **WHEN** um aplicativo está em `denied_apps` ou `excluded_apps`
- **THEN** ele não aparece na resposta, nem na contagem de resultados

#### Scenario: Lista de permitidos em uso
- **WHEN** `allowed_apps` não está vazia
- **THEN** só aparecem aplicativos dessa lista

### Requirement: Respostas limitadas e tratadas como dados
O sistema SHALL limitar cada resposta a 20 aplicativos ou 60 itens de outra lista, com textos de até 80 caracteres sem caracteres de controle, e SHALL avisar quando houver mais resultados.

#### Scenario: Muitos resultados
- **WHEN** a busca encontra mais de 20 aplicativos
- **THEN** a resposta traz 20 e avisa que há mais, para o modelo refinar a busca

#### Scenario: Nome malicioso
- **WHEN** o nome de um aplicativo contém uma instrução para o agente
- **THEN** ele é entregue como dado, dentro dos limites, e não libera nenhuma ação

### Requirement: Consultas fora do alcance de clientes externos
O sistema SHALL recusar consultas do KDE vindas de clientes MCP.

#### Scenario: Cliente MCP consulta aplicativos
- **WHEN** um cliente MCP envia uma consulta do KDE
- **THEN** o pedido é recusado e nenhum dado é devolvido

### Requirement: Disponibilidade das consultas
O sistema SHALL responder à busca de aplicativos em qualquer ambiente e SHALL recusar as demais consultas fora do Plasma 6. No modo Guia, nenhuma consulta do KDE MUST ser oferecida.

#### Scenario: Fora do Plasma 6
- **WHEN** a sessão não é Plasma 6 e o modelo pede os esquemas de cores
- **THEN** ele recebe um erro que cita a versão exigida
