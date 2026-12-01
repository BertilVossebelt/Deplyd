# <img src="docs/logo/deplyd-heading.svg" alt="" width="40" height="46" align="absmiddle"> Deplyd

_Is my pull request deployed?_

GitHub's deployments page shows one row per deploy run with one commit title.
It never shows which commits went out, so answering this by hand means opening runs,
reading logs, and comparing SHAs. Even then, a cherry-pick, a revert or a newer deploy
that failed is easy to miss.

Deplyd does all of that for you. It names the commit each environment was last
deployed from and tells you which of your changes are in it, also when they were
squashed, cherry-picked, rebased or reverted. It warns when a newer deploy failed or is
still running, and can ask your server which commit it runs. It works for any repo that
deploys through GitHub Actions or GitHub Deployments, which is where services like
Vercel and Netlify record their deploys.

Built for the case where you cannot change anything: no access to the servers, no
authority over the deploy workflows, no pipeline step you are allowed to add. It
installs nothing into your repository.

![deplyd reporting what is deployed, checking a pull request, registering a notification hook, and watching a deploy go live](docs/demo.gif)


## Install

**macOS and Linux**

```bash
curl -fsSL https://raw.githubusercontent.com/BertilVossebelt/Deplyd/main/install.sh | sh
```

**Windows**

```powershell
irm https://raw.githubusercontent.com/BertilVossebelt/Deplyd/main/install.ps1 | iex
```

Then open a new terminal and run `deplyd status` from inside any repo.

## Quick start

For each target, `deplyd status` shows the commit it runs and which of your changes
are live there or still pending. A target is a part of your app that deploys on its own,
like an API or a website. [Output](docs/output.md) explains the report line by line.

```bash
deplyd status                    - what each target is running, and what is pending
deplyd status pr 412             - is that pull request live?
deplyd watch -E production       - deploys and changes going live, as they happen
deplyd watch --background        - watch in the background
deplyd config                    - show the detected configuration
```

`dp` is short for `deplyd`. Commands shorten as long as they stay unambiguous. So something like `dp s p 412` works as well.
`deplyd <command> --help` lists the options of each command.
See [Commands](docs/commands.md) for the full list.

## Documentation

- [Install](docs/install.md): from source, authentication, unattended installs, uninstalling
- [Commands](docs/commands.md): every command and option
- [Watching](docs/watching.md): in the background, at login and at boot
- [Hooks](docs/hooks.md): kick your own scripts on each event
- [Scripting](docs/scripting.md): exit codes and JSON output
- [Output](docs/output.md): how to read a report, and the terms it uses
- [Verdicts](docs/verdicts.md): how Deplyd decides what is deployed
- [Configuration](docs/configuration.md): the two settings files, correcting the detection, GitHub Deployments
- [API usage](docs/api-usage.md): GitHub requests per command
- [Read-only](docs/read-only.md): the guards, and where Deplyd writes

## Read-only

Deplyd never writes to GitHub and never changes your code. Every run tests the
guards that enforce this, and `deplyd check` shows the result.

## Limitations

- Deploys outside GitHub Actions are seen only through GitHub Deployments. A service
  that records none is invisible.
- Workflows that deploy a branch input or call another workflow need the run log, and
  GitHub deletes logs after the retention period. Past that the target is `UNCERTAIN`.
- One workflow serving several environments needs its jobs to declare `environment:`.
- Only github.com. GitHub Enterprise Server is not supported.
- The repo is read from the `origin` remote. In a fork where `origin` is your fork,
  the report is about the fork.

## Development

Dot-source the dev installer to put a build of the current tree on PATH for that
terminal only. Nothing is written to your profile or rc file.

**macOS and Linux**

```bash
. ./dev-install.sh
```

| Option      | Description                                   |
|-------------|-----------------------------------------------|
| `--release` | build with the release profile                |
| `--persist` | install it for real, to test the uninstaller  |
| `--revert`  | undo `--persist`                              |

**Windows**

```powershell
. .\dev-install.ps1
```

| Option     | Description                                   |
|------------|-----------------------------------------------|
| `-Release` | build with the release profile                |
| `-Persist` | install it for real, to test the uninstaller  |
| `-Revert`  | undo `-Persist`                               |

**Tests**

```bash
cargo test
```

The tests need no GitHub account or network.

Cutting a release is in [RELEASING.md](RELEASING.md).

## Licence

MIT, copyright Bertil Vossebelt.

Provided as-is, with no warranty and no obligation on me to maintain or support it.
Deciding whether it is safe to point at your repositories is your call.
