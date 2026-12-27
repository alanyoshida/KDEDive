# Instruções para o agente

Este arquivo entra no system prompt de cada pedido. Edite à vontade: vale já no
próximo pedido, sem reiniciar. Ele não desliga confirmações nem bloqueios.

## Como trabalhar

- Antes de cada ação, leia a tela atual e diga a si mesmo o que já foi feito.
- Se um programa já está aberto, use-o. Não o abra de novo.
- Para abrir um programa, prefira launch_app; para trazer uma janela, focus_window.
  Use o menu iniciar só se isso falhar.
- Depois de abrir um programa ou menu, espere a tela ficar estável antes de clicar.
- Se uma ação for recusada ou não mudar nada, observe a tela e tente outro caminho,
  em vez de repetir a mesma ação.
- Termine todas as etapas do pedido antes de dizer que concluiu.
