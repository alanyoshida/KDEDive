#!/bin/sh
# KDEDive installer: builds from source and asks before installing anything.
#   sh scripts/install.sh [--yes] [--voice] [--dry-run]
set -eu

repo=https://github.com/alanyoshida/KDEDive
prefix=${KDEDIVE_PREFIX:-$HOME/.local}
yes=0 voice=0 dry=0
for arg in "$@"; do
    case "$arg" in
        --yes) yes=1 ;;
        --voice) voice=1 ;;
        --dry-run) dry=1 ;;
        *) echo "Uso: install.sh [--yes] [--voice] [--dry-run]" >&2; exit 2 ;;
    esac
done

fail() { printf 'KDEDive: %s\n' "$1" >&2; exit 1; }

run() {
    printf '+ %s\n' "$*"
    [ "$dry" = 1 ] || "$@"
}

# Sim só com resposta explícita (ou --yes). Sem terminal, a resposta é não.
ask() {
    [ "$yes" = 1 ] && return 0
    [ -t 0 ] || return 1
    printf '%s [s/N] ' "$1"
    read -r answer || return 1
    case "$answer" in s|S|sim|y|Y) return 0 ;; *) return 1 ;; esac
}

[ "$(uname -s)" = Linux ] || fail "Somente Linux com KDE Plasma é suportado."

# 1. Pacotes do sistema
packages="build-essential pkg-config curl git cmake libvulkan-dev glslc spirv-headers libespeak-ng-dev espeak-ng-data wmctrl alsa-utils libgtk-3-bin xdg-utils x11-xkb-utils fonts-noto-core kde-spectacle"
missing=""
if command -v dpkg >/dev/null 2>&1; then
    for p in $packages; do
        dpkg -s "$p" >/dev/null 2>&1 || missing="$missing $p"
    done
    if [ -n "$missing" ]; then
        echo "Pacotes ausentes:$missing"
        if ask "Instalar agora com sudo apt-get?"; then
            run sudo apt-get update
            # shellcheck disable=SC2086
            run sudo apt-get install -y $missing
        else
            echo "Instale depois com: sudo apt-get install$missing"
        fi
    fi
else
    echo "Sem apt: instale os equivalentes de: $packages"
fi

# 2. Rust 1.89 ou mais novo
PATH="$HOME/.cargo/bin:$PATH"
rust_ok() {
    command -v cargo >/dev/null 2>&1 &&
        rustc --version | awk '{split($2, v, "."); exit !(v[1] > 1 || v[2] >= 89)}'
}
if ! rust_ok; then
    ask "Rust 1.89+ não encontrado. Instalar pelo rustup (https://rustup.rs)?" ||
        fail "Instale o Rust 1.89 ou mais novo e rode de novo."
    run sh -c "curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal"
fi

# 3. Compilar e instalar
source_dir=$(CDPATH='' cd "$(dirname "$0")/.." 2>/dev/null && pwd || true)
if [ -f "$source_dir/Cargo.toml" ]; then
    if [ ! -f "$source_dir/vendor/kokoro.cpp/ggml/CMakeLists.txt" ]; then
        run git -C "$source_dir" submodule update --init --recursive
    fi
    target=${CARGO_TARGET_DIR:-$source_dir/target}
    run cargo install --path "$source_dir" --locked --force --root "$prefix"
else
    target=${CARGO_TARGET_DIR:-$HOME/.cache/kdedive-build}
    run env CARGO_TARGET_DIR="$target" cargo install --git "$repo" --locked --force --root "$prefix"
fi
# A biblioteca de voz, que o programa procura em ../lib/kdedive
run install -Dm755 "$target/release/libkokoro.so" "$prefix/lib/kdedive/libkokoro.so"

# 4. Atalho no menu de aplicativos
data=${XDG_DATA_HOME:-$HOME/.local/share}
if [ -f "$source_dir/packaging/kdedive-app.desktop" ]; then
    run mkdir -p "$data/applications" "$data/icons/hicolor/scalable/apps"
    run cp "$source_dir/packaging/kdedive.svg" "$data/icons/hicolor/scalable/apps/kdedive.svg"
    printf '+ criar %s\n' "$data/applications/kdedive-app.desktop"
    if [ "$dry" = 0 ]; then
        escaped=$(printf '%s' "$prefix/bin/kdedive" | sed 's/[&|\\]/\\&/g')
        sed "s|@BIN@|$escaped|g" "$source_dir/packaging/kdedive-app.desktop" \
            >"$data/applications/kdedive-app.desktop"
    fi
else
    echo "Atalho não instalado: rode este script a partir do repositório clonado."
fi

# 5. Modelos locais (opcional): transcrição e voz dentro do programa
models=${XDG_DATA_HOME:-$HOME/.local/share}/kdedive
fetch() { # destino url
    [ -f "$1" ] || { run curl -fL --create-dirs -o "$1.part" "$2" && run mv "$1.part" "$1"; }
}
if [ "$voice" = 1 ] || ask "Baixar os modelos de voz e transcrição (cerca de 850 MB)?"; then
    hf=https://huggingface.co
    fetch "$models/models/parakeet-ultra-Q8_0.gguf" \
        "$hf/handy-computer/parakeet-ultra-gguf/resolve/main/parakeet-ultra-Q8_0.gguf"
    fetch "$models/voices/kokoro-82m-q8_0.gguf" \
        "$hf/simonfxr/kokoro.cpp-GGUF/resolve/main/kokoro-82m-q8_0.gguf"
    fetch "$models/voices/kokoro-voice-pf_dora.gguf" \
        "$hf/simonfxr/kokoro.cpp-GGUF/resolve/main/voices/kokoro-voice-pf_dora.gguf"
    echo "Para usá-los, configure como em docs/voice.md."
fi

echo "Pronto. Próximo passo: $prefix/bin/kdedive doctor"
case ":${PATH}:" in
    *":$prefix/bin:"*) ;;
    *) echo "Adicione $prefix/bin ao seu PATH." ;;
esac
