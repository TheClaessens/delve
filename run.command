#!/bin/zsh
set -eu
cd "${0:A:h}"
if ! command -v cargo >/dev/null; then
    arch=$(uname -m)
    [[ $arch == arm64 ]] && arch=aarch64
    export PATH="$HOME/.cargo/bin:$HOME/.rustup/toolchains/stable-$arch-apple-darwin/bin:/opt/homebrew/opt/rustup/bin:/usr/local/opt/rustup/bin:$PATH"
fi
# `new` keeps the saved game under another name and starts over.
[[ ${1-} == new ]] && set -- run -- new
(( $# )) || set -- run
exec cargo "$@"
