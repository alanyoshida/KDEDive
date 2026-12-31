---
title: Segurança
description: O que saber antes de deixar um agente usar a sua área de trabalho.
---

O KDEDive envia capturas da tela ao provedor de modelo que você configurar e executa cliques e teclas na sua sessão. Ele é experimental e não passou por auditoria própria.

## O que sai do computador

- As capturas do monitor observado e o texto dos pedidos vão para o provedor de modelo configurado.
- Com um modelo em servidor local, no mesmo computador, eles ficam na sua máquina.
- A transcrição e a voz das respostas podem rodar dentro do próprio KDEDive.

## O que pede confirmação

No modo padrão, cliques por coordenada **não** pedem confirmação. Para confirmar cada passo, use `execution_mode = "step_confirm"`. Para aprovar o caminho antes do início, ligue a [confirmação de plano](/KDEDive/guia/recursos/#plano-antes-de-agir).

## Como parar

Clique, aperte uma tecla, use `Esc` ou o botão **Parar**. Por padrão, só mover o mouse não interrompe o agente. O item **Mouse pausa as ações** no menu muda isso.

## Chaves

Guarde chaves com `kdedive credential set`. Não as coloque no arquivo de configuração.

## Relatar um problema

Use o [relato privado de vulnerabilidade](https://github.com/alanyoshida/KDEDive/security/advisories/new).
