#!/bin/sh
set -e

if ! command -v cargo >/dev/null 2>&1; then
    echo "Rust is not installed. Installing it with rustup..."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
    . "$HOME/.cargo/env"
fi

cargo install --git https://github.com/Selfnify/Edr --locked --force

echo ""
echo "edr is installed. Try: edr --help"
echo "If the command is not found, open a new terminal or run: . \"\$HOME/.cargo/env\""
