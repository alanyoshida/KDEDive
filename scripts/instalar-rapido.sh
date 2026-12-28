#!/bin/sh
# Compila e instala para testar no dia a dia. A compilação incremental refaz só
# o que mudou; a primeira vez é demorada. Para instalar do zero, use install.sh.
set -eu

root=$(CDPATH='' cd "$(dirname "$0")/.." && pwd)
prefix=${KDEDIVE_PREFIX:-$HOME/.local}
target=${CARGO_TARGET_DIR:-$root/target}
PATH="$HOME/.cargo/bin:$PATH"

cd "$root"
cargo build --release --locked \
    --config 'profile.release.lto=false' \
    --config 'profile.release.incremental=true' \
    --config 'profile.release.codegen-units=256'

# Guarda a versão anterior para poder voltar.
if [ -x "$prefix/bin/kdedive" ]; then
    cp -p "$prefix/bin/kdedive" "$prefix/bin/kdedive.anterior"
fi
install -Dm755 "$target/release/kdedive" "$prefix/bin/kdedive"
install -Dm755 "$target/release/libkokoro.so" "$prefix/lib/kdedive/libkokoro.so"
echo "Instalado em $prefix/bin/kdedive. Feche e abra o KDEDive para usar."
