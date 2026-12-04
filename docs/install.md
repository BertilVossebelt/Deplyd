# Install

The installers download the release, check it, put `deplyd` and `dp` on your PATH,
install the GitHub CLI if it is missing, sign you in, and turn on completion.
[Installers](installers.md) lists each step and every file they change.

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
token. See [Watching](watching.md#at-boot).

> [!NOTE]
> **Why the GitHub CLI?**
> `gh auth login` signs you in with access you already have. There is no personal
> access token to create and renew, and no organisation admin who has to approve
> one. The downside is that Deplyd depends on `gh`, which the installers install
> when it is missing.

### Access

Deplyd only reads from GitHub. The token needs read access to these parts of the repo:

| Permission      | Used for                                         |
|-----------------|--------------------------------------------------|
| `actions`       | workflow runs, jobs and job logs                 |
| `deployments`   | deployments and their statuses                   |
| `pull-requests` | pull requests and the pull requests of a commit  |
| `contents`      | commits, to find their pull requests             |

`gh auth login` asks for the `repo` scope, which covers private repos. `gh auth status`
shows the scopes of your token. For a fine-grained token or the `GITHUB_TOKEN` of a CI
job, give read access to the four permissions in the table.

When the token has no access, Deplyd finds no runs instead of showing an error. See
[Troubleshoot](troubleshoot.md#no-deploy-runs-found).

## Options

The installers read these environment variables.

| Variable             | Description                                          | Default                            |
|----------------------|------------------------------------------------------|------------------------------------|
| `DEPLYD_INSTALL_DIR` | where to put `deplyd` and `dp`                       | `~/.local/bin`, or `%LOCALAPPDATA%\Programs\deplyd` on Windows |
| `DEPLYD_VERSION`     | a release tag to install                             | the latest release                 |
| `DEPLYD_YES`         | answer yes to every install question, for unattended installs |                                   |
| `DEPLYD_REMOVE_GH`   | remove the GitHub CLI too, for an unattended uninstall |                                  |

For example, this runs an unattended install.

**macOS and Linux**

```bash
curl -fsSL https://raw.githubusercontent.com/BertilVossebelt/Deplyd/main/install.sh | DEPLYD_YES=1 sh
```

**Windows**

```powershell
$env:DEPLYD_YES = 1; irm https://raw.githubusercontent.com/BertilVossebelt/Deplyd/main/install.ps1 | iex
```

## Update

`deplyd update` checks for a newer release and prints the install command for your
system. Run that command to update. It is the same command as for a new install.

The installer replaces the binary where it is, so you do not need to uninstall first.
The installer also restarts the [background watchers](watching.md), so they run the new
version. [Installers](installers.md) explains each step.

When you installed from source, run `cargo install --path crates/deplyd` again in an
updated clone. Then run `deplyd watch restart` to move the background watchers to the
new version.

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
