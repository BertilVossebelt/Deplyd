# <img src="docs/logo/deplyd-heading.svg" alt="" width="40" height="46" align="absmiddle"> Deplyd

_Is my pull request deployed?_

Documentation: [bertilvossebelt.github.io/Deplyd](https://bertilvossebelt.github.io/Deplyd/)

GitHub's deployments page shows one row per deploy run with one commit title.
It never shows which commits went out, so answering this by hand means opening runs,
reading logs, and comparing SHAs. Even then, a cherry-pick, a revert or a newer deploy
that failed is easy to miss.

Deplyd does these checks for you. It names the commit each environment was last
deployed from and tells you which of your changes are in it, also when they were
squashed, cherry-picked, rebased or reverted. It warns when a newer deploy failed or is
still running, and can ask your server which commit it runs. It works for repos that
deploy through GitHub Actions or GitHub Deployments, which is where services like
Vercel and Netlify record their deploys.

Built for the case where you cannot change anything: no access to the servers, no
authority over the deploy workflows, no pipeline step you are allowed to add. It
installs nothing into your repository.

![deplyd reporting what is deployed, checking a pull request, registering a notification hook, and watching a deploy go live](docs/demo.gif)


## Install

Run the installer for your system.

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
deplyd status                          # what each target is running, and what is pending
deplyd status pr 412                   # is that pull request live?
deplyd watch --environment production  # deploys and changes going live, as they happen
deplyd watch --background              # watch in the background
deplyd config                          # show the detected configuration
```

`dp` is short for `deplyd`. Commands shorten as long as they stay unambiguous. So something like `dp s p 412` works as well.
`deplyd <command> --help` lists the options of each command.
See [Commands](docs/commands.md) for the full list.

## Read-only

Deplyd never writes to GitHub and never changes your code. Every run tests the
guards that enforce this, and `deplyd check` shows the result.

## Limitations

- Deploys outside of GitHub Actions are seen only through GitHub Deployments. Deplyd cannot
  see a service that records none.
- Workflows that deploy a branch input or call another workflow need the run log, and
  GitHub deletes logs after the retention period. For a run Deplyd had not read before, it then uses the deployment record or an older run, and the target state is `UNCERTAIN`. When no run of the target can be read, the verdict for that target is `UNKNOWN`.
- One workflow serving several environments needs its jobs to declare `environment:`.
- Only github.com. GitHub Enterprise Server is not supported.

## Development

See [Development](docs/development.md) to build from source and run the checks.
Cutting a release is in [RELEASING.md](RELEASING.md).

## Licence

MIT, copyright Bertil Vossebelt.

Provided as-is, with no warranty and no obligation on me to maintain or support it.
Deciding whether it is safe to point at your repositories is your call.
