# Money Owed

Track money owed to you or by you, for anyone. A small Rust desktop app for Sparky Linux (and other Debian-based Linux).

![icon](assets/icon.png)

## What it does

- **Accounts:** each loan is its own account, even when one person has several. The left side groups loans by person and shows each person's total ("owes you" or "you owe").
- **Balance box:** type the starting balance once and press Set. After that the box shows the live balance and can't be typed in. To fix the starting balance, use **Settings**.
- **Add Payment:** money paid toward the loan. It lowers the balance.
- **Add Charge:** money added to what is owed. It raises the balance.
- Every payment and charge has an amount, a date and a note. The history shows the balance after each one. Entries can be deleted.
- **Settings** (per loan): rename the person or loan, switch who owes whom, change the starting balance, or delete the loan.
- **No account limit.** The app warns you when the data file passes 2 MB, and more strongly past 10 MB. (A loan with a few hundred entries is only a few KB.)

Coming later: interest (none, or a percentage rate) and PDF export of one account.

## Install on Sparky Linux

1. Install the build tools and Rust (one time). Sparky's own `rustc` package is too old, so use rustup:

   ```bash
   sudo apt install build-essential git curl libxkbcommon-x11-0
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   source "$HOME/.cargo/env"
   ```

2. Get the code and install the app:

   ```bash
   git clone https://github.com/Triqstr/money-owed.git
   cd money-owed
   ./install.sh
   ```

   The first build takes a few minutes. Afterwards, **Money Owed** is in your applications menu (under Office).

To update later: `cd money-owed && git pull && ./install.sh`.

## Where your data is kept

`~/.local/share/money-owed/data.json`. The previous version is kept next to it as `data.json.bak` each time the app saves. Copy that folder to back up your records.

## For developers

```bash
cargo run      # run from source
cargo test     # unit tests for money math, totals and saving
```
