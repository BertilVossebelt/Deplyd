# Installers

The installers are `install.sh` for macOS and Linux, and `install.ps1` for Windows. You
run them with `curl | sh` or `irm | iex`, so they run with your permissions before you
can read them. This page lists what they download, what they check, and which files
they change. [Install](install.md) has the commands and the options.

## Install

The installers take these steps in this order. A step up to and including Binary that
fails stops the install, and only a `gh` the installer already added stays. Most later
steps stop the install too when they fail, but the binary stays installed. The sign-in
never stops the install, and neither does the completion on Windows. When you skip the
sign-in, the installer prints the command to sign in later.

| Step       | Description                                                                 |
|------------|-----------------------------------------------------------------------------|
| Release    | finds the latest release on GitHub, or uses `DEPLYD_VERSION`                |
| GitHub CLI | installs `gh` when it is missing, after it asks you                         |
| Download   | downloads the archive for your system to a temporary folder                 |
| Checksum   | compares the archive with the release's `SHA256SUMS`                        |
| Provenance | runs `gh attestation verify` on the archive                                 |
| Binary     | puts `deplyd` and `dp` in the install directory                             |
| PATH       | adds the install directory to your PATH. On macOS and Linux, the line in your startup file is written last |
| Sign-in    | runs `gh auth login` when you are not signed in, after it asks you          |
| Completion | adds shell completion to your shell's startup file                          |

### GitHub CLI

Deplyd reads GitHub with the token of the GitHub CLI, and the installer uses `gh` to
check the download. So the installer installs `gh` before it downloads anything.

On macOS it uses Homebrew. On Linux it uses `apt-get`, `dnf`, `pacman` or `zypper`
with `sudo`. This is the only step that needs root, and the installer asks first. On
Windows it uses `winget`, which needs no administrator.

The check needs `gh` 2.49 or newer. With an older `gh` the installer stops and asks
you to update it.

### Checks

The installer checks the archive twice before it installs anything:

- **Checksum**: the SHA-256 of the archive must match the entry in `SHA256SUMS`. This
  shows that the download is complete and is the published file.
- **Provenance**: `gh attestation verify` checks the Sigstore attestation of the
  archive. This shows that the release workflow of this repo built the archive.

The attestation is read from `attestation.json` in the release, so this check needs no
sign-in. The first releases published no `attestation.json`. For those, the installer
asks the GitHub API instead, which needs a sign-in.

[RELEASING.md](../RELEASING.md#checking-what-came-out) shows how to run both checks
yourself.

### Files

The installer changes only the files in this table.

| File                     | macOS and Linux                         | Windows                                         |
|--------------------------|-----------------------------------------|-------------------------------------------------|
| `deplyd`                 | `~/.local/bin/deplyd`                   | `%LOCALAPPDATA%\Programs\deplyd\deplyd.exe`     |
| `dp`                     | a symlink to `deplyd`                   | a hard link to `deplyd.exe`                     |
| PATH                     | a line in your shell's startup file     | your user PATH, not the machine's               |
| Completion               | a block in your shell's startup file    | a block in your PowerShell profile. An old block in the profile of the current host is removed |

`DEPLYD_INSTALL_DIR` changes the install directory. When the system cannot make the
link, `dp` is a copy of `deplyd`. When a `dp` from another program is already on your
PATH, the installer leaves it alone and makes no `dp`.

The shell's startup file is `~/.bashrc`, `~/.zshrc` or `~/.config/fish/config.fish`,
chosen from `$SHELL`. On Windows the profile is `$PROFILE.CurrentUserAllHosts`, so the
VS Code terminal also gets completion. For another shell, the installer skips
completion and prints the command to add it.

The completion block sits between `# >>> deplyd completions >>>` and
`# <<< deplyd completions <<<`. A new install replaces the block and does not add a
second one. The first time the installer removes lines from a startup file, it saves a
copy of that file with `.deplyd-bak` at the end of its name. Adding lines makes no
copy. On macOS and Linux the uninstaller makes that copy too, when there is none
yet, even when it removes nothing.

### Running watchers

The installer replaces the binary in the install directory. When a
[background watcher](watching.md) runs from that binary, the installer runs
`deplyd watch restart` after the install, so every watcher continues on the new
version.

Windows cannot overwrite a program that is running. So the installer renames the old
`deplyd.exe` to a name that ends in `.old`, and removes it during a later install.

## Uninstall

The uninstaller removes what the installer put there, and nothing else. It stops
before it removes anything when deplyd is still running, for example as a background
watcher. Stop each watcher first with `deplyd watch stop <id>`. `deplyd list watchers` shows
the ids.

| Item                     | Result                                                          |
|--------------------------|-----------------------------------------------------------------|
| `deplyd`                 | removed                                                         |
| `dp`                     | removed, but only when it is the link or copy the installer made |
| Startup entries          | removed. These are what `--at-login` and `--at-boot` wrote. A scheduled task needs an elevated shell; without one, the uninstaller says so and leaves it |
| Completion block         | removed from the startup file or profile                        |
| PATH                     | the line or the user PATH entry the installer added is removed  |
| Install directory        | kept on macOS and Linux. On Windows, the default directory is removed when it is empty |
| Settings and cache       | kept. `--purge` (`-Purge` in PowerShell) removes them           |
| `.deplyd.json` in repos  | kept                                                            |
| GitHub CLI               | kept, unless you answer yes, or set `DEPLYD_REMOVE_GH`          |

`DEPLYD_YES` does not answer the question about the GitHub CLI, because other programs
can use `gh`. When `gh` is removed, its sign-in stays on the machine.

[< README](../README.md)
