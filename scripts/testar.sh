#!/bin/sh
# Todos os testes, em paralelo, sem acesso à sua tela, configuração ou rede.
#   scripts/testar.sh                          tudo
#   scripts/testar.sh -E 'binary(=cli_suite)'  só uma parte (filtro do nextest)
set -eu

root=$(CDPATH='' cd "$(dirname "$0")/.." && pwd)
for tool in bwrap cargo-nextest; do
    PATH="$HOME/.cargo/bin:$PATH" command -v "$tool" >/dev/null 2>&1 || {
        echo "Falta $tool (sudo apt install bubblewrap; cargo install cargo-nextest --locked)" >&2
        exit 1
    }
done
PATH="$HOME/.cargo/bin:$PATH"

# Cada binário de teste roda pela caixa isolada.
triple=$(rustc -vV | sed -n 's/^host: //p' | tr 'a-z-' 'A-Z_')
export "CARGO_TARGET_${triple}_RUNNER=$root/scripts/testar-caixa.sh"
export LC_ALL=C CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
unset DISPLAY WAYLAND_DISPLAY XAUTHORITY

# A caixa monta uma pasta vazia por cima desta, que precisa existir.
mkdir -p "$(getent passwd "$(id -u)" | cut -d: -f6)/.config/kdedive"

cd "$root"
# Os três testes pulados precisam de serviços ao vivo.
exec cargo nextest run --locked --config-file scripts/testar-nextest.toml "$@" -- \
    --skip waker_and_wait_wake \
    --skip live_interruption_or_tool_cancellation \
    --skip targeted_live_cancellation
