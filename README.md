# Ward's IOUs

Track money owed to you or by you, for anyone. A small Rust desktop app for Sparky Linux (and other Debian-based Linux).

![icon](assets/icon.png)

## What it does

- **Accounts:** each loan is its own account, even when one person has several. The left side groups loans by person and shows each person's total ("owes you" or "you owe").
- **Balance box:** type the starting balance once and press Set. After that the box shows the live balance and can't be typed in. To fix the starting balance, use **Settings**.
- **Add Payment:** money paid toward the loan. It lowers the balance.
- **Add Charge:** money added to what is owed. It raises the balance.
- Every payment and charge has an amount, a date and a note. The history shows the balance after each one. Entries can be deleted.
- **Settings** (per loan): rename the person or loan, switch who owes whom, change the starting balance, or delete the loan.
- **Updates:** Settings can check for a new version, install it and restart the app.
- **No account limit.** The app warns you when the data file passes 2 MB, and more strongly past 10 MB. (A loan with a few hundred entries is only a few KB.)

Coming later: interest (none, or a percentage rate) and PDF export of one account.

## Install on Sparky Linux

Open a terminal and paste these lines:

```bash
sudo apt install build-essential git curl libxkbcommon-x11-0
cd ~
git clone https://github.com/Triqstr/wards-ious.git
cd wards-ious
./install.sh
```

`install.sh` checks your Rust version. This app needs Rust 1.95 or newer. If yours is older (the one from apt usually is), the script installs a current Rust for your user only. Your apt Rust is left alone. The first build takes a few minutes. Afterwards, **Ward's IOUs** is in your applications menu (under Office).

## Update

Open **Settings** in the app and click **Check for updates**. If there is a new version, click **Update now**, then **Restart now**. The update is built on your computer, so it can take a few minutes. Your records are not touched. Keep the folder you installed from (`wards-ious`, or `money-owed` if you installed before the name change), because updates are built there.

If your version doesn't have that button yet, or an update fails, run this in a terminal:

```bash
cd ~/wards-ious   # or ~/money-owed if you installed before the name change
git pull
./install.sh
```

## Where your data is kept

`~/.local/share/money-owed/data.json`. The previous version is kept next to it as `data.json.bak` each time the app saves. Copy that folder to back up your records.

## For developers

```bash
cargo run      # run from source
cargo test     # unit tests for money math, totals and saving
```

## Project status

Ward's IOUs is in **alpha**. I use it once in a while, and nobody else has tried it yet. A version number starting with 0 means the app isn't finished, and things may still change.

Check important balances against your own records.

Goals before 1.0:

- Other people have used it without serious problems.
- New versions always open data files saved by older ones.

Interest and PDF export may come after 1.0.

**Back up your records:** close the app and copy the folder `~/.local/share/money-owed/` to another disk. The app keeps only one earlier version, from just before the last save.

**Report bugs:** open an issue at https://github.com/Triqstr/wards-ious/issues. Leave out names and amounts.

## Support Ward's IOUs

Ward's IOUs is free. If it is useful to you, you can support it on [Ko-fi](https://ko-fi.com/futureflow). There is also a **♥ Donate** link at the bottom of the accounts list.

## How this was made

I am not a programmer by background. The code was written with the help of an AI assistant (Claude, by Anthropic). I direct the design and test the app. Bug reports and code reviews are welcome.
