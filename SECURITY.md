# Segurança

KDEDive é um fork do [DeskDive](https://github.com/lymvista/DeskDive). Não há binários
oficiais nem auditoria própria.

## O que saber antes de usar

- Capturas do monitor observado e o texto dos pedidos vão para o provedor de modelo
  configurado. Só endereços de loopback ficam na máquina.
- No modo `standard`, cliques por coordenada **não** pedem confirmação. Use
  `execution_mode = "step_confirm"` para confirmar cada passo.
- Mexer no mouse ou no teclado pausa a automação. Use o botão Parar para encerrar.
- Com voz ligada, use a palavra de ativação para que outras falas não virem comandos.
- Guarde chaves com `kdedive credential set`. Não as coloque no arquivo de configuração.

## Relatar um problema

Use o [relato privado de vulnerabilidade](https://github.com/alanyoshida/KDEDive/security/advisories/new).
Se a falha também existir no original, avise os mantenedores do DeskDive.
