---
title: Recursos do dia a dia
description: Push-to-talk, confirmação de fala, plano antes de agir e skills.
---

## Segurar para falar

No menu do painel, em **Microfone**, troque **Aberto** por **Segurar tecla**. O KDEDive só ouve enquanto a tecla está pressionada, e não é preciso dizer a palavra de ativação. A tecla padrão é `F9`; mude em **Atalho para falar**.

## Confirmação de fala

Com **Confirmação de fala** ligada, o texto reconhecido aparece no painel e espera por você. Corrija o que for preciso e aperte `Enter` para enviar. A escolha fica em `control.confirm_speech`.

## Plano antes de agir

Em pedidos com várias etapas, o agente mostra um plano antes de começar. O item **Confirmação de plano** decide se ele espera:

- **Ligado:** nada é executado até você aprovar com `Enter` ou com o botão. `Esc` cancela.
- **Desligado** (padrão): o plano aparece e a execução começa.

Aprovar o plano não libera as outras permissões, que continuam no **Modo de permissão**. A escolha fica em `control.confirm_plan`.

## Skills

Uma skill é um conjunto de instruções que o modelo abre quando o pedido combina com a descrição dela. O KDEDive já traz a `planejamento`. Para criar as suas, ponha um arquivo `.md` por skill em `~/.config/kdedive/skills/`:

```markdown
---
name: janelas-kde
description: Onde mudar o comportamento das janelas no KDE.
---
Abra as Configurações do Sistema e vá em Gerenciamento de janelas.
```

Ela vale já no próximo pedido. Uma skill sua com o mesmo nome de uma que vem junto a substitui. Skills não desligam confirmações nem bloqueios.

## Instruções permanentes

O arquivo `~/.config/kdedive/AGENTS.md` entra em todos os pedidos. Escreva nele o que o agente deve fazer sempre. Ele orienta o modelo, mas não desliga confirmações nem bloqueios.

## Atalhos de outros programas

Antes de apertar uma combinação com `Ctrl`, o KDEDive confere se outro programa a registrou como atalho global. Se sim, ele não aperta e usa o menu do aplicativo.
