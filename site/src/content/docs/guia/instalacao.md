---
title: Instalação
description: Requisitos, instalação a partir do código e primeiro uso do KDEDive.
---

O KDEDive ainda é experimental e não tem binários publicados. O instalador compila o programa a partir do código e **pergunta antes** de instalar cada dependência.

## O que você precisa

| Item | Requisito |
| --- | --- |
| Sistema | Linux x86_64, testado no Ubuntu 26.04.1 LTS |
| Ambiente gráfico | KDE Plasma em sessão **X11**, testado no Plasma 6.6.7 |
| Placa de vídeo | Recomendada uma com Vulkan. Sem ela, voz e transcrição ficam bem mais lentas |
| Memória de vídeo | Cerca de 1,3 GB livres para a voz local |
| Áudio | Microfone e saída de som |
| Modelo de linguagem | Uma chave de provedor (por exemplo, Anthropic) ou um servidor local (por exemplo, LM Studio) |

## Instalar

```bash
git clone --recurse-submodules https://github.com/alanyoshida/KDEDive.git
cd KDEDive
sh scripts/install.sh
```

Para ver o que seria feito sem instalar nada, use `sh scripts/install.sh --dry-run`.

## Primeiro uso

```bash
kdedive doctor           # confere o ambiente
kdedive run              # voz e texto
kdedive run --text-only  # somente texto
```

Depois, abra o **KDEDive** pelo menu de aplicativos do KDE. Ele roda em segundo plano, sem terminal. Para encerrar, clique com o botão direito no atalho e escolha **Parar o KDEDive**.

Na primeira execução, a placa de vídeo prepara os modelos e o carregamento pode levar cerca de um minuto.

A configuração fica em `~/.config/kdedive/kdedive.toml`. Veja o [guia de voz](/KDEDive/docs/voz/) para falar com o agente e a [referência de configuração](/KDEDive/docs/configuracao/) para o restante.
