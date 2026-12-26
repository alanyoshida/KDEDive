# KDEDive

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
- Transcrição vazia (ruído) não desliga mais o microfone.

## Instalação

Ainda não há binários publicados. Compile a partir do código (Rust 1.89 ou mais novo):

```bash
sudo apt install wmctrl alsa-utils
git clone https://github.com/alanyoshida/KDEDive.git
cd KDEDive
cargo install --path . --locked
kdedive doctor
```

A configuração fica em `~/.config/kdedive/kdedive.toml`. Veja
[kdedive.example.toml](kdedive.example.toml) e a [referência](docs/configuration.md).

```bash
kdedive run              # voz e texto
kdedive run --text-only  # somente texto
```

## Segurança

O KDEDive envia capturas da tela ao provedor de modelo que você configurar e executa
cliques e teclas na sua sessão. Leia [SECURITY.md](SECURITY.md) antes de usar.

## Documentação

[Arquitetura](docs/architecture.md) · [CLI e TUI](docs/cli-and-tui.md) ·
[Configuração](docs/configuration.md) · [Wayland](docs/wayland.md) ·
[Voz em tempo real](docs/realtime.md) · [Protocolo](docs/host-protocol.md) ·
[Eventos](docs/session-events.md)

A documentação técnica vem do projeto original e ainda pode citar outros sistemas.

## Licença

MIT ou Apache-2.0, à sua escolha, como no original. Veja [LICENSE-MIT](LICENSE-MIT),
[LICENSE-APACHE](LICENSE-APACHE) e [NOTICE](NOTICE).
