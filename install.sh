#!/usr/bin/env bash
# Builds Money Owed and installs it for the current user (no sudo needed).
set -euo pipefail
cd "$(dirname "$0")"

if ! command -v cargo >/dev/null 2>&1; then
  echo "Rust is not installed. Install it first:"
  echo "  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
  exit 1
fi

cargo build --release

install -Dm755 target/release/money-owed "$HOME/.local/bin/money-owed"
install -Dm644 assets/icon.png "$HOME/.local/share/icons/hicolor/512x512/apps/money-owed.png"
install -Dm644 assets/icon.svg "$HOME/.local/share/icons/hicolor/scalable/apps/money-owed.svg"
install -Dm644 packaging/money-owed.desktop "$HOME/.local/share/applications/money-owed.desktop"
sed -i "s|^Exec=.*|Exec=$HOME/.local/bin/money-owed|" "$HOME/.local/share/applications/money-owed.desktop"
command -v update-desktop-database >/dev/null && update-desktop-database "$HOME/.local/share/applications" || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q "$HOME/.local/share/icons/hicolor" 2>/dev/null || true

echo "Installed. Find 'Money Owed' in your applications menu, or run: $HOME/.local/bin/money-owed"
