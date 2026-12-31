# KDEDive

[![Fork de DeskDive](https://img.shields.io/badge/fork_de-DeskDive-555?style=flat-square&logo=github)](https://github.com/lymvista/DeskDive)
[![KDE Plasma](https://img.shields.io/badge/KDE_Plasma-X11-1D99F3?style=flat-square&logo=kdeplasma&logoColor=white)](#escopo)
[![Linux](https://img.shields.io/badge/Linux-only-FCC624?style=flat-square&logo=linux&logoColor=black)](#instalação)
[![Rust 1.89+](https://img.shields.io/badge/Rust-1.89%2B-CE412B?style=flat-square&logo=rust&logoColor=white)](Cargo.toml)
[![Licença](https://img.shields.io/badge/licen%C3%A7a-MIT_ou_Apache--2.0-blue?style=flat-square)](#licença)
[![Status](https://img.shields.io/badge/status-experimental-orange?style=flat-square)](SECURITY.md)

Agente de voz e visão que controla o **KDE Plasma** no Linux. Você pede por voz ou
texto, ele observa a tela, clica, digita e responde.

> **KDEDive é um fork do [DeskDive](https://github.com/lymvista/DeskDive)**, criado a
> partir da versão 0.5.2. O projeto original, seu código e os créditos pertencem aos
> autores do DeskDive. Este fork não é afiliado a eles nem endossado por eles.

## Escopo

Por enquanto o foco é somente o KDE Plasma:

| Sessão | Situação |
|---|---|
| Plasma X11 | suportada e usada no desenvolvimento |
| Plasma Wayland | compilação opcional (`--features wayland`), com limitações |
| macOS e Windows | removidos deste fork |

## Mexer o mouse durante uma tarefa

Por padrão, mover o mouse ou rolar a página não interrompe o agente. Para
assumir o controle, clique, aperte uma tecla, use `Esc` ou o botão **Parar**.
O item **Mouse pausa as ações** no menu faz o movimento voltar a pausar. O
agente usa o mesmo ponteiro que você: se o mouse se mover no instante de um
clique dele, o clique pode cair no lugar errado.

## O painel durante as capturas

O KDEDive lê a tela sem esconder o painel: o pedaço atrás dele é reconstruído a partir
das próprias janelas, e as barras de título vêm do KWin. O painel não aparece nas imagens
enviadas ao modelo. Se houver dúvida sobre o que está atrás dele, ele some por um
instante, como antes. Isso acontece com uma janela transparente, com fundo desfocado ou
escurecida por um diálogo aberto, e com a Visão geral ou a lupa do KWin.

O KWin só autoriza isso se todos os atalhos `.desktop` que abrem o KDEDive tiverem a linha
`X-KDE-DBUS-Restricted-Interfaces=org.kde.KWin.ScreenShot2`. O instalador já cria o atalho
com ela.

## Se o KDEDive não abrir

Em uma sessão Wayland, o KDEDive avisa que precisa do **Plasma (X11)**. Se ele
morrer enquanto carrega (por exemplo, por uma falha do driver da placa de
vídeo), o ícone tenta abrir até três vezes antes de avisar.

## Skills do agente

Uma skill é um conjunto de instruções que o modelo abre quando o pedido combina
com a descrição dela. O KDEDive já traz a `planejamento`. Para criar as suas,
ponha um arquivo `.md` por skill em `~/.config/kdedive/skills/`:

```markdown
---
name: janelas-kde
description: Onde mudar o comportamento das janelas no KDE.
---
Abra as Configurações do Sistema e vá em Gerenciamento de janelas.
```

Vale já no próximo pedido. Uma skill sua com o mesmo nome de uma que vem junto a
substitui. Skills não desligam confirmações nem bloqueios.

## Comandos do KDE

No Plasma 6, o modelo pode fazer algumas coisas direto, sem clicar na tela. A
lista é fechada; o que não está nela ele continua fazendo pela tela.

| Comando | O que faz | Confirmação |
| --- | --- | --- |
| `open_settings` | Abre uma página das Configurações do Sistema | Não |
| `window_minimize`, `window_maximize`, `window_restore`, `window_tile_left`, `window_tile_right` | Age na janela ativa | Não |
| `window_close` | Fecha a janela ativa | Sempre |
| `overview`, `show_desktop`, `desktop_next`, `desktop_previous` | Visão geral e áreas de trabalho | Não |
| `set_color_scheme` | Aplica um esquema de cores já instalado | No modo padrão, sim |
| `search_store` | Abre o Discover pesquisando um texto; não instala nada | Não |

"Não" vale para o modo de permissão padrão e os que confirmam menos. No modo
que confirma cada passo, todos pedem confirmação, e a simulação não executa nada.
O texto de `search_store` vai para o Discover, que pode consultar as fontes de
software configuradas na internet.

Há também três consultas, que só leem: as páginas de configuração, os esquemas
de cores e os aplicativos instalados. **O que a consulta encontra (por exemplo,
identificador, nome e categorias dos aplicativos) vai para o provedor do
modelo.** O resultado não é gravado nos registros. Aplicativos em
`excluded_apps`, `denied_apps` ou fora de `allowed_apps` não aparecem.

Para desligar os comandos, ponha no arquivo de configuração:

```toml
[policy]
denied_actions = ["kde_action"]
```

Para `open_settings` e `search_store`, as regras de `launch_app` também valem.
Um avaliador externo que não conheça `kde_action` recusa o pedido.
As consultas não têm chave própria para desligar. Clientes MCP não têm acesso a
comandos nem a consultas. São usados `systemsettings`, `kcmshell6`,
`plasma-discover`, `plasma-apply-colorscheme`, `wmctrl` e os atalhos globais do
KWin.

## Atalhos de outros programas

Antes de apertar uma combinação com `Ctrl`, o KDEDive confere se outro programa
a registrou como atalho global (um ditado em `Ctrl+Shift+S`, por exemplo). Se
sim, ele não aperta e o agente usa o menu do aplicativo.

## Plano antes de agir

Em pedidos com várias etapas, o agente mostra um plano antes de começar. O item
**Confirmação de plano** no menu decide se ele espera:

- **Ligado:** nada é executado até você aprovar o cartão com `Enter` ou o botão.
  O KDEDive recusa qualquer ação do modelo sem um plano aprovado, mesmo em um
  pedido de um passo só.
  `Esc` cancela.
- **Desligado** (padrão): o plano aparece e a execução começa.

Aprovar o plano não libera as outras permissões; isso continua no **Modo de
permissão**. A escolha fica em `control.confirm_plan`.

## Gravação para depuração

Com `debug_captures = true` na seção `[control]` do `kdedive.toml`, o KDEDive guarda em
`~/.config/kdedive/debug/` as capturas enviadas ao modelo e uma linha do tempo com o
pedido, o resumo do raciocínio, o que o modelo disse, as ações pedidas e os resultados.

As capturas mostram **tudo o que estava na tela**, inclusive senhas visíveis e mensagens.
Os arquivos só podem ser lidos pelo seu usuário, ficam no máximo 24 horas (até 300
capturas) e não são enviados a lugar nenhum. O padrão é desligado.

## Instruções para o agente (AGENTS.md)

O arquivo `~/.config/kdedive/AGENTS.md` entra no system prompt de cada pedido. Ele é
criado com um texto inicial na primeira execução com voz; edite com o que quiser que o
agente faça sempre. A mudança vale no próximo pedido. Ele orienta o modelo, mas não
desliga confirmações nem bloqueios.

## Diferenças em relação ao original

- Correções para KDE X11: confirmação de cliques, espera por menus e janelas.
- Balão com a resposta abaixo do painel flutuante, sem marcas de markdown.
- Colar com Ctrl+V no campo de texto do painel.
- Botão no menu para ligar e desligar a resposta falada.
- Push-to-talk com atalho configurável pelo menu.
- Transcrição dentro do programa (transcribe.cpp, Vulkan), com escolha e download de modelos no menu.
- Voz das respostas dentro do programa (kokoro.cpp, Vulkan), sem servidor, com escolha de voz no menu.
- Onda do microfone ao lado de "Ouvindo", balão com o comando e histórico em `voice.log`.
- Transcrição vazia (ruído) não desliga mais o microfone.

## Requisitos de sistema

| Item | Requisito |
|---|---|
| Sistema | Linux x86_64. Desenvolvido e testado no Ubuntu 26.04.1 LTS |
| Ambiente gráfico | KDE Plasma em sessão **X11**. Testado no Plasma 6.6.7 (KWin X11 6.6.4, Qt 6.10.2) |
| Placa de vídeo | recomendada uma com Vulkan (testado: NVIDIA RTX 2080 SUPER). Sem ela, voz e transcrição usam o processador e ficam bem mais lentas |
| Memória de vídeo | cerca de 1,3 GB livres para transcrição e voz locais |
| Disco | alguns GB para compilar, mais os modelos: 706 MB (Parakeet Ultra) e 135 MB (voz) |
| Áudio | microfone e saída de som via ALSA |
| Modelo de linguagem | uma chave de provedor (ex.: Anthropic) ou um servidor local (ex.: LM Studio) |
| Internet | para compilar, baixar modelos e usar um provedor na nuvem |

Na primeira execução depois de instalar ou atualizar, a placa de vídeo prepara os
modelos e o carregamento pode levar cerca de um minuto. O painel mostra
"Carregando modelos…" e só libera o microfone e os comandos quando termina.

## Instalação

Ainda não há binários publicados. O instalador compila a partir do código e
**pergunta antes** de instalar cada dependência:

```bash
git clone --recurse-submodules https://github.com/alanyoshida/KDEDive.git
cd KDEDive
sh scripts/install.sh            # --dry-run mostra o que seria feito
```

Depois de instalado, abra o **KDEDive** pelo menu de aplicativos do KDE (ou pelo
KRunner). Ele roda em segundo plano, sem terminal. Para encerrar, clique com o botão
direito no atalho e escolha **Parar o KDEDive**, ou rode `kdedive daemon stop`.

### Dependências

Para instalar à mão (Ubuntu, Kubuntu, Debian):

```bash
# compilar
sudo apt install build-essential pkg-config curl git cmake
# transcrição e voz locais na placa de vídeo
sudo apt install libvulkan-dev glslc spirv-headers libespeak-ng-dev espeak-ng-data
# usar no KDE: janelas, áudio, abrir apps, teclado, fontes e captura
sudo apt install wmctrl alsa-utils libgtk-3-bin xdg-utils x11-xkb-utils fonts-noto-core kde-spectacle
# Rust 1.89 ou mais novo (https://rustup.rs)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# o código da voz (kokoro.cpp) vem como submódulo
git submodule update --init --recursive

cargo install --path . --locked --root ~/.local
# a biblioteca de voz fica ao lado do programa
install -Dm755 target/release/libkokoro.so ~/.local/lib/kdedive/libkokoro.so
```

| Opcional | Para quê |
|---|---|
| Docker (`sudo apt install docker.io`) | só se preferir [voz ou transcrição em servidor](docs/voice.md) |
| [LM Studio](https://lmstudio.ai) ou outro servidor compatível | modelo local |
| Chave de um provedor (ex.: Anthropic) | modelo na nuvem, com `kdedive credential set` |

### Primeiro uso

```bash
kdedive doctor           # confere o ambiente
kdedive run              # voz e texto
kdedive run --text-only  # somente texto
```

A configuração fica em `~/.config/kdedive/kdedive.toml`. Veja
[kdedive.example.toml](kdedive.example.toml) e a [referência](docs/configuration.md).
Para falar com o agente e ouvir as respostas, siga o **[guia de voz](docs/voice.md)**.

## Segurança

O KDEDive envia capturas da tela ao provedor de modelo que você configurar e executa
cliques e teclas na sua sessão. Leia [SECURITY.md](SECURITY.md) antes de usar.

## Documentação

[Voz](docs/voice.md) · [Arquitetura](docs/architecture.md) · [CLI e TUI](docs/cli-and-tui.md) ·
[Configuração](docs/configuration.md) · [Wayland](docs/wayland.md) ·
[Voz em tempo real](docs/realtime.md) · [Protocolo](docs/host-protocol.md) ·
[Eventos](docs/session-events.md)

A documentação técnica vem do projeto original e ainda pode citar outros sistemas.

## Licença

MIT ou Apache-2.0, à sua escolha, como no original.

A voz local usa o [eSpeak NG](https://github.com/espeak-ng/espeak-ng), que é GPL-3.0.
Um binário compilado com o recurso `local-tts` só pode ser distribuído nos termos da
GPL. Para compilar sem ele: `--no-default-features --features tray,local-stt`.

 Veja [LICENSE-MIT](LICENSE-MIT),
[LICENSE-APACHE](LICENSE-APACHE) e [NOTICE](NOTICE).
