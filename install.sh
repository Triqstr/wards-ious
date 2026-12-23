#!/usr/bin/env bash
# Builds Money Owed and installs it for the current user (no sudo needed).
set -euo pipefail
cd "$(dirname "$0")"

NEED_MINOR=95   # this app needs Rust 1.95 or newer

# Prefer a rustup install in ~/.cargo over an older system (apt) Rust.
if [ -f "$HOME/.cargo/env" ]; then
  # shellcheck disable=SC1091
  . "$HOME/.cargo/env"
fi

rust_ok() {
  command -v cargo >/dev/null 2>&1 || return 1
  local minor
  minor=$(rustc --version 2>/dev/null | sed -E 's/^rustc 1\.([0-9]+).*/\1/')
  [ -n "$minor" ] && [ "$minor" -ge "$NEED_MINOR" ]
}

if ! rust_ok; then
  echo "Your Rust is missing or too old: $(rustc --version 2>/dev/null || echo 'not installed')."
  echo "This app needs Rust 1.$NEED_MINOR or newer. Installing a current Rust for your user with rustup..."
  echo "(Your system Rust from apt is left alone.)"
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --no-modify-path
  # shellcheck disable=SC1091
  . "$HOME/.cargo/env"
  rust_ok || { echo "Rust install did not work. Please send the messages above to Claude."; exit 1; }
fi
echo "Using $(rustc --version)"

# Lets the app know which version it is, for "Check for updates" in Settings.
MONEY_OWED_COMMIT=$(git rev-parse HEAD 2>/dev/null || true)
export MONEY_OWED_COMMIT

cargo build --release

install -Dm755 target/release/money-owed "$HOME/.local/bin/money-owed"
install -Dm644 assets/icon.png "$HOME/.local/share/icons/hicolor/512x512/apps/money-owed.png"
install -Dm644 assets/icon.svg "$HOME/.local/share/icons/hicolor/scalable/apps/money-owed.svg"
install -Dm644 packaging/money-owed.desktop "$HOME/.local/share/applications/money-owed.desktop"
sed -i "s|^Exec=.*|Exec=$HOME/.local/bin/money-owed|" "$HOME/.local/share/applications/money-owed.desktop"
command -v update-desktop-database >/dev/null && update-desktop-database "$HOME/.local/share/applications" || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q "$HOME/.local/share/icons/hicolor" 2>/dev/null || true

echo "Installed. Find 'Money Owed' in your applications menu, or run: $HOME/.local/bin/money-owed"
