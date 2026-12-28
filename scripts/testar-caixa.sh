#!/bin/sh
# Usado pelo testar.sh: roda um binário de teste isolado dos outros e de você.
# Rede só local, /tmp próprio e uma pasta de configuração vazia.
account=$(getent passwd "$(id -u)" | cut -d: -f6)
exec bwrap --die-with-parent --unshare-net --unshare-pid \
    --bind / / --dev-bind /dev /dev --proc /proc \
    --tmpfs "$account/.config/kdedive" \
    --perms 1777 --tmpfs /tmp --perms 1777 --dir /tmp/.X11-unix \
    --perms 0700 --dir /tmp/home \
    --setenv HOME /tmp/home --setenv XDG_RUNTIME_DIR /tmp/home \
    "$@"
