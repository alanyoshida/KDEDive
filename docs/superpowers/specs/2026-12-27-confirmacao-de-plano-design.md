# Plano antes de agir, com confirmação opcional

Data: 2026-12-27. Estado: implementado.

**Mudança após o teste:** o modelo nem sempre chamava o plano. Com a
confirmação ligada, o KDEDive agora recusa qualquer ação sem plano aprovado,
inclusive em pedidos de um passo só (o plano aceita de 1 a 8 etapas).

## Intenção

Um pedido falado costuma ser curto ("abrir o Kate, criar um arquivo, escrever
um lembrete e salvar com a data de hoje"). Antes de agir, o agente transforma o
pedido em um passo a passo. Quem pediu vê o que vai ser feito e, se quiser,
aprova antes.

## Objetivos

- Pedidos com várias etapas ganham um plano antes da primeira ação.
- Um item no menu, **Confirmação de plano**, ligado ou desligado.
- **Ligado:** nada é executado antes da aprovação.
- **Desligado:** o plano aparece e a execução segue sem esperar.

## Fora do escopo

- Plano com coordenadas ou cliques fixos.
- Plano para pedidos de um passo só ("abra a calculadora") e para perguntas.
- Editar o plano no cartão.
- O sistema de skills. Este recurso não depende dele.

## Comportamento

Cada etapa descreve um resultado que dá para conferir na tela, não um clique:

```
┌ Plano ──────────────────────────────┐
│ 1. Kate aberto                      │
│ 2. Documento novo e vazio           │
│ 3. Lembrete escrito                 │
│ 4. Arquivo salvo como 2026-12-27.md │
│        [Enter] Aprovar  [Esc] Não   │
└─────────────────────────────────────┘
```

- `Enter` aprova e `Esc` cancela a tarefa, com as mesmas proteções do cartão de
  permissão (um `Enter` apertado antes de o cartão aparecer não vale).
- Os botões do cartão fazem o mesmo com o mouse.
- Se a tela sair diferente do esperado, o modelo ajusta o caminho. Um plano
  novo, com etapas diferentes, é mostrado de novo e, com o modo ligado, pede
  nova aprovação.
- Aprovar o plano não libera nenhuma outra permissão. O **Modo de permissão**
  continua decidindo o que pede confirmação.

## Abordagens consideradas

| Abordagem | Vantagem | Custo |
|---|---|---|
| **Ferramenta própria de plano** (escolhida) | O KDEDive recebe as etapas em lista, mostra e segura a execução | Uma ida e volta a mais com o modelo no começo |
| Chamada separada só para planejar | Comportamento mais previsível | Todo pedido fica mais lento e caro |
| Só instrução no texto do sistema | Mais simples | Nada garante que o modelo espere a aprovação |

A ferramenta própria foi escolhida porque a espera pela aprovação é garantida
pelo programa, e não pela boa vontade do modelo.

## Decisões

- O modo vem **desligado** (proposta minha: não muda o fluxo de quem já usa).
- A escolha do menu fica salva na configuração, como os outros modos.
- Com o modo ligado, o KDEDive recusa qualquer ação enquanto não houver um plano
  aprovado para um pedido de várias etapas. Quem decide se o pedido tem várias
  etapas é o modelo; para um passo só, ele age direto. Ou seja, a garantia vale
  para "não executar antes de aprovar o plano apresentado", não para "todo
  pedido longo terá plano".

## Restrições

- Somente Plasma em sessão X11, como o resto do app.
- Sem mudança no que é enviado para fora do computador além do próprio plano,
  que faz parte da conversa com o modelo.

## O que fica para a implementação

- Nome e formato da ferramenta, e o texto que orienta o modelo.
- Desenho do cartão, reaproveitando o de permissão quando der.
- Como marcar a etapa atual, se isso sair sem complicar.
- Testes: com o modo ligado, nenhuma ação antes da aprovação; `Esc` cancela;
  com o modo desligado, a execução não espera.
