---
name: implementar
description: "Etapa 3: implementar a proposta aprovada."
model: sonnet
disable-model-invocation: true
---
Implemente a proposta aprovada em openspec/changes/ com a skill openspec-apply-change, tarefa por tarefa, com os testes. Se não houver openspec/ ou proposta aprovada, pare e avise.
Ao terminar, chame os agentes nesta ordem: testes, conferencia-proposta, seguranca, revisor. Chame seguranca-critica só se a mudança tocar numa parte crítica. Não faça commit.

Pedido: $ARGUMENTS
