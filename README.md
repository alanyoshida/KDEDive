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

## Diferenças em relação ao original

- Correções para KDE X11: confirmação de cliques, espera por menus e janelas.
- Balão com a resposta abaixo do painel flutuante, sem marcas de markdown.
- Colar com Ctrl+V no campo de texto do painel.
- Botão no menu para ligar e desligar a resposta falada.
- Push-to-talk com atalho configurável pelo menu.
- Transcrição dentro do programa (transcribe.cpp, Vulkan), com escolha e download de modelos no menu.
- Onda do microfone ao lado de "Ouvindo", balão com o comando e histórico em `voice.log`.
- Transcrição vazia (ruído) não desliga mais o microfone.

## Instalação

Ainda não há binários publicados. O instalador compila a partir do código e
**pergunta antes** de instalar cada dependência:

```bash
git clone https://github.com/alanyoshida/KDEDive.git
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
sudo apt install build-essential pkg-config curl git
# transcrição local na placa de vídeo
sudo apt install cmake libvulkan-dev glslc spirv-headers
# usar no KDE: janelas, áudio, abrir apps, teclado, fontes e captura
sudo apt install wmctrl alsa-utils libgtk-3-bin xdg-utils x11-xkb-utils fonts-noto-core kde-spectacle
# Rust 1.89 ou mais novo (https://rustup.rs)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

cargo install --path . --locked --root ~/.local
```

| Opcional | Para quê |
|---|---|
| Docker (`sudo apt install docker.io`) | [respostas faladas](docs/voice.md) e, se quiser, transcrição em servidor |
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

MIT ou Apache-2.0, à sua escolha, como no original. Veja [LICENSE-MIT](LICENSE-MIT),
[LICENSE-APACHE](LICENSE-APACHE) e [NOTICE](NOTICE).
