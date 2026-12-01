# Install

The installers download the release, check it, put `deplyd` and `dp` on your PATH,
install the GitHub CLI if it is missing, sign you in, and turn on completion.

## From source

Requires Rust 1.98 or newer.

```bash
git clone https://github.com/BertilVossebelt/Deplyd.git
cd Deplyd && cargo install --path crates/deplyd
```

Then sign in with `gh auth login` and add completion with `deplyd completions <shell>`.

## Authentication

Deplyd uses `GITHUB_TOKEN` when it is set. Otherwise it uses the token of the GitHub
CLI (`gh auth token`). A watcher started at boot cannot always reach the GitHub CLI's
token; see [Watching](watching.md#at-boot).

## Options

| Variable             | Description                                          | Default                            |
|----------------------|------------------------------------------------------|------------------------------------|
| `DEPLYD_INSTALL_DIR` | where to put it                                      | `~/.local/bin`, or `%LOCALAPPDATA%\Programs\deplyd` on Windows |
| `DEPLYD_VERSION`     | a release tag to install                             | the latest release                 |
| `DEPLYD_YES`         | answer yes to every question, for unattended installs |                                   |
| `DEPLYD_REMOVE_GH`   | remove the GitHub CLI too, for an unattended uninstall |                                  |

**macOS and Linux**

```bash
curl -fsSL https://raw.githubusercontent.com/BertilVossebelt/Deplyd/main/install.sh | DEPLYD_YES=1 sh
```

**Windows**

```powershell
$env:DEPLYD_YES = 1; irm https://raw.githubusercontent.com/BertilVossebelt/Deplyd/main/install.ps1 | iex
```

## Uninstall

The uninstaller removes what the installer put there, and nothing else. Add
`--purge` (`-Purge` in PowerShell) to also remove settings and cache.

**macOS and Linux**

```bash
curl -fsSL https://raw.githubusercontent.com/BertilVossebelt/Deplyd/main/install.sh | sh -s -- --uninstall
```

**Windows**

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/BertilVossebelt/Deplyd/main/install.ps1))) -Uninstall
```

`iex` cannot pass a switch, so the script runs as a block. `$env:DEPLYD_UNINSTALL = 1`
and `$env:DEPLYD_PURGE = 1` do the same with a plain `irm … | iex`.

`deplyd uninstall` prints the right command for this machine.

[< README](../README.md)
