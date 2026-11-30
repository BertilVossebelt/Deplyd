# <img src="docs/logo/deplyd-heading.svg" alt="" width="40" height="46" align="absmiddle"> Deplyd

_Is my pull request deployed?_

GitHub's deployments page shows one row per deploy run with one commit title.
It never shows which commits went out, so answering this by hand means opening runs,
reading logs, and comparing SHAs.

Deplyd does that for you. It names the commit each environment was last deployed
from and tells you which of your changes are in it. It works for any repo that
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

**From source** 

Requires Rust 1.98 or newer.

```bash
git clone https://github.com/BertilVossebelt/Deplyd.git
cd Deplyd && cargo install --path crates/deplyd
```

Then open a new terminal and run `deplyd status` from inside any repo. `dp` is the
same binary under a shorter name, so `dp status` works too.

If you built from source, sign in with `gh auth login` and add completion with
`deplyd completions <shell>`.

## Usage

Deplyd reports per target: one thing a deploy ships, usually one job in a deploy
workflow, like `deploy-api`. An environment can have several targets.

```
deplyd status                     what each target is running, what is pending, and your changes in it
       status pr <number>         is that pull request live?
       status commit <ref>        is that commit live? any ref, HEAD included
       status run <id>            what that deploy run or deployment brought, per target

       watch                      deploys and changes going live, as they happen
       watch pr <number>          the same, until that pull request is live
       watch commit <ref>         the same, for any ref
       watch stop <id>            ask a background watcher to stop, at boot too
       watch restart <id>         restart background watchers
       watch start <id>           start an at-login or at-boot watch now
       watch log <id>             what a watcher last said

       list environments          environments that -E accepts
       list runs                  recent deploy runs and deployments, with their IDs
       list authors               names that -A accepts
       list watchers              what is watching in the background
       list hooks                 scripts a watcher kicks

       hooks add <script>         kick this when something happens
       hooks remove <script>      stop kicking it
       hooks test                 kick them all with a made-up event

       config                     what detection concluded about this repo
       config init                write that out as a file you can correct

       remember author <name>     what -A means when you leave it off
       remember environment <env> the same for -E
       remember repo <path>       the same for --repo-path
       remember depth <n>         the same for -D
       remember every <duration>  how often a watch looks, when not told
       remember <default> reset   forget that default again

       completions                shell completion scripts
       quota                      what is left of GitHub's hourly allowance
       check                      prove it can only read
       update                     whether a newer release is out
       uninstall                  how to remove it from this machine
```
Each word shortens as long as it stays unambiguous, so with `dp` commands like
`dp li env` or even `dp s p 412 -E s` work.

Every command offers only the options it acts on, so `deplyd <command> --help` is the
short list that applies to it.

| Option                    | Taken by                                                                     |
|---------------------------|------------------------------------------------------------------------------|
| `-E, --environment <env>` | `status`, `watch`, `config`, `list runs`; a prefix will do                   |
| `-A, --author <name>`     | `status`, `watch`, `config`; default `git config user.name`                  |
| `--anyone`                | the same, every author rather than yours                                     |
| `-D, --depth <n>`         | `status`, `watch`; how far back, default 200                                 |
| `-T, --take <n>`          | `status`; how many to list, default 10                                       |
| `-S, --skip <n>`          | `status`; skip this many, for paging                                         |
| `-J, --json`              | `status`, `watch`; machine-readable output                                   |
| `--repo-path <path>`      | anything that opens a repo, default the cwd                                  |
| `-F, --force`             | `config init`, to rewrite a file that exists                                 |
| `-h, --help`              | anything; on `status` and `watch` it also explains the terms the report uses |

## Watching

`deplyd watch` looks again every so often and prints what changed: a deploy starting,
succeeding or failing, and a change crossing from pending to live. `-E`, `-A` and
`--anyone` narrow it as they do `status`.

```bash
deplyd watch --anyone -E production
deplyd watch pr 412 --for 2h          # exits 0 or 1 the moment it is live
deplyd watch commit HEAD              # the same, for any ref
deplyd watch --every 5m --json        # one JSON object per line, per event
```

| Option                |                                              |
|-----------------------|----------------------------------------------|
| `--every <duration>`  | how often to look, default 60s, floor 10s    |
| `--for <duration>`    | stop after this long                         |
| `-B, --background`    | let go of the terminal and keep watching     |
| `--at-login`          | and again when you log in                    |
| `--at-boot`           | and again when the machine starts, for servers |

### In the background

`deplyd watch --background` gives you the terminal back and writes what it sees
to a log instead.

```bash
deplyd watch --background -E production
deplyd list watchers            # what is running
deplyd watch log a1b2c3         # what one last said
deplyd watch stop a1b2c3        # ask it to stop
```

### At login

`--at-login` also writes the watch into wherever this machine looks at login.
It implies `--background`.

```bash
deplyd watch --at-login -E production
deplyd list watchers            # marks it "at login"
deplyd watch stop a1b2c3        # stops it, and stops it coming back
deplyd watch start d4e5f6       # start it now, without waiting for the next login
```

### At boot, on a server

`--at-boot` starts the watch when the machine starts, whether anyone logs in or
not. Together with a hook, a server can announce every deploy. It runs under, and
uses the hooks of, the user account that set it up.

```bash
deplyd hooks add ./example-hooks/slack.sh
deplyd watch --at-boot --anyone -E staging --every 5m
deplyd watch --at-boot --anyone -E production --every 5m
```

A watcher looks at one environment, so each one gets its own. On Windows,
`--at-boot` needs an elevated shell. macOS is not supported.

On Windows the task cannot read what `gh` keeps in the Credential Manager. Set
`GITHUB_TOKEN` as a user environment variable instead, and the hook's own variables
the same way.

When GitHub's hourly allowance of API requests runs out, a watcher waits for the
refill. `deplyd quota` shows what is left.

## Hooks

A watcher can kick your own scripts when something happens. Register them once;
every event is handed to each one as a single JSON object on stdin.

```bash
deplyd hooks add ./notify.sh   # register
deplyd list hooks              # list them
deplyd hooks test              # kick them all with a made-up event
deplyd hooks remove ./notify.sh
```

| Field         |                                                                        |
|---------------|------------------------------------------------------------------------|
| `kind`        | `deploy.started`, `deploy.succeeded`, `deploy.failed` or `change.live` |
| `environment` | which environment the watcher looks at, absent when there is none      |
| `label`       | which target it concerns                                               |
| `id`          | a run id, a pull request number, or a short sha                        |
| `title`       | the run's or the change's title                                        |
| `url`         | where to go and look                                                   |
| `author`      | who wrote the change, absent for a deploy                              |
| `actor`       | who started the deploy run, absent for a change                        |
| `finishedAt`  | when the deploy finished, absent while it runs and for a change        |
| `targets`     | `deploy.succeeded` only: what it brought, shaped as `status run --json` |

[example-hooks/](example-hooks/) has working examples to copy:

| Script                     |                                                       |
|----------------------------|-------------------------------------------------------|
| `notify.ps1`, `notify.sh`  | a desktop notification on Windows, macOS or Linux     |
| `slack.ps1`, `slack.sh`    | a Slack message per deploy, with what it brought      |

[example-hooks/README.md](example-hooks/README.md) explains how to set them up,
including the Slack app.

A hook gets 30 seconds, then it is stopped. One that fails is reported and the
watch carries on. Running watchers pick up hooks you add or remove later.

## In a script

`status pr` and `status commit` exit on their verdict, so no parsing is needed:

```bash
deplyd status pr 412 -E production
[ $? -le 1 ] || echo "not deployed"
```

| Exit |                                                              |
|------|--------------------------------------------------------------|
| `0`  | deployed, and every server confirms it: `VERIFIED`           |
| `1`  | deployed, on evidence with nothing shaky about it            |
| `2`  | could not run                                                |
| `3`  | not deployed, including a change no target covers            |
| `4`  | reverted                                                     |
| `5`  | not merged                                                   |
| `6`  | no such pull request, or no access to it                     |
| `7`  | deployed, but a target is `UNCERTAIN`: read the report first |

Accept `0` and `1` to be strict, or only `0` when every target is in `verify`.
`watch` exits on the same codes.

`--json` prints one document and nothing else. `deplyd status --json` lists every target
and change, and exits `0` whenever it could answer at all.

## What it reports

Per target:

|             |                                                                               |
|-------------|-------------------------------------------------------------------------------|
| the date    | when that target finished deploying, not when the commit was written          |
| `DEPLYD`    | built and released, with no newer deploy failing or in flight                 |
| `VERIFIED`  | `DEPLYD`, and the server's version endpoint runs the same commit              |
| `UNCERTAIN` | a newer deploy did not complete, the commit could not be read reliably, or the server runs another commit |
| `because`   | what made it uncertain: the run that failed, or the reading that did not hold |
| `server`    | the commit the version endpoint named, or why it could not be asked           |
| `skipped`   | steps the run skipped. Changes to those are not live                          |

Per change:

|                                |                                                                             |
|--------------------------------|-----------------------------------------------------------------------------|
| `DEPLYD in <sha>`              | it is in the deployed commit                                                |
| `VERIFIED in <sha>`            | it is in the deployed commit, and the server runs that commit               |
| `DEPLYD in <sha> as a copy`    | the commit is absent but the same change is there, cherry-picked or rebased |
| `REVERTED undone before <sha>` | it shipped, then was undone before the deployed commit                      |
| `NOT DEPLYD deployed <sha>`    | neither the commit nor an equivalent change is there                        |
| `NOT MERGED`                   | still open, or closed without merging                                       |
| `NOT COVERED`                  | it changed no path any target covers                                        |

Nothing outside the server can prove the process actually restarted. If the server
tells which commit it runs, set `verify` and a match becomes `VERIFIED`.

## Deploys outside Actions

Services like Vercel deploy without a workflow, but record each deploy on GitHub as
a deployment. Deplyd reads these as deploys, so everything works the same as for
Actions. A repository with no deploy workflows needs no setup.

```
$ deplyd status -E production

production  -  3 targets

  STOREFRONT  everything
  + DEPLYD     b5357988f  2026-11-27 15:05  Round cutout corners in the render (#6371)
    deployment 8111717504
```

Each GitHub environment becomes a target. The part before the dash is the
environment and the part after it is the label, so `Production – storefront`
shows up as `STOREFRONT` under `-E production`.

If a repository has both deploy workflows and deployments, list the deployment
environments in `.deplyd.json`:

```json
{
  "deployments": ["Production – web", "Preview – web"]
}
```

## Adapting it to your repo

GitHub Actions is flexible enough that detection will not always land. `deplyd config`
shows what it concluded; `deplyd config init` writes that out as a file you can
correct. Every key is optional. Move it to the repo root as `.deplyd.json` and commit
it to share the fixes.

```json
{
  "deployPattern": "deploy|release|shipit",
  "environments": {
    "production": { "workflows": ["shipit.yml"] },
    "staging": {}
  },
  "ignoreJobs": ["merge", "notify", "smoke"],
  "targetJobs": ["ship-it"],
  "scopes": {
    "API": ["services/api"],
    "WEB": ["services/web"]
  },
  "syncBranches": ["main", "staging"],
  "groupMergedCommits": true,
  "verify": [
    {
      "environment": "production",
      "target": "API",
      "url": "https://api.example.com/version",
      "field": "build.commit"
    },
    {
      "environment": "production",
      "target": "WEB",
      "url": "https://www.example.com/version.txt"
    }
  ],
  "deployments": ["Production – web", "Preview – web"]
}
```

| Key                             | Fixes                                                                       |
|---------------------------------|-----------------------------------------------------------------------------|
| `deployPattern`                 | a deploy workflow not being found, or a non-deploy one being treated as one |
| `environments`                  | the wrong environment list. Your names replace the detected ones            |
| `environments.<name>.workflows` | the wrong workflows for an environment. An explicit list always wins        |
| `ignoreJobs`                    | a job showing up as a target that should not                                |
| `targetJobs`                    | a job that should be a target and is not                                    |
| `scopes`                        | which paths a target covers. Keyed by the label reported                    |
| `syncBranches`                  | a sync between branches, like `main` into `staging`, showing up as a change |
| `groupMergedCommits`            | each commit of a merged pull request showing up as its own row              |
| `deployments`                   | deploys made outside Actions, like Vercel's, being left out                 |
| `verify`                        | no proof that the server runs the deployed commit                           |

`syncBranches` lists branches whose squash-merged pull requests are syncs, not changes.

`groupMergedCommits: true` shows one row per pull request merged with a merge commit.
The merge subject names the pull request. If it does not, GitHub is asked which pull
request the merge merged.

`verify` names a version endpoint per target, which gets a GET. `field`
is a dotted path to the commit in a JSON answer; without it the whole answer is read.
The commit may sit inside other text, like `0.2.829+b23de9a393`, and may be short.
Without `environment` or `target` an entry applies to all of them. The first match wins.

### What detection looks for

| It is treated as    | When                                                                                                                                                                                   |
|---------------------|----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| a deploy workflow   | the filename or `name:` contains `deploy`, `release`, `publish`, `ship` or `cd`; or a job declares an `environment:`; or a step uses a known deploy action or runs an applying command |
| an environment      | the name appears in the filename, in a job's `environment:`, or in a `workflow_dispatch` choice input                                                                                  |
| a target            | a job that ships: it declares an `environment:`, runs a known deploy or publish step, or hands off to another workflow                                                                 |
| that target's scope | the job's `defaults.run.working-directory`; or a directory all its steps agree on; or the workflow's own `paths:` trigger filter                                                       |

A job's name becomes its label, so `deploy-api` reports as `API`. Environments are
optional: a repo with one `deploy.yml` and none at all works.

## What it costs

GitHub usually allows a token 5,000 API requests per hour. `deplyd quota` shows what is left.
Some answers never change, so deplyd keeps them on disk, up to 2,000 per repository.
Those are paid once.

Per command, in GitHub requests. W is the number of deploy workflows the environment
reads. R is the number of runs read: at most 15 per workflow, until every target is
found and three more runs show nothing new.

| Command                 | Every time                                                                     | Once                                                    |
|-------------------------|--------------------------------------------------------------------------------|---------------------------------------------------------|
| `status`                | W run lists, R jobs lists, a `git fetch`                                       | 1 log per deploy job, if its workflow deploys an input ref or calls another workflow |
| `status pr`             | W run lists, R jobs lists, 1 for the pull request, a `git fetch` only if the commit is missing | 1 log per deploy job, if its workflow deploys an input ref or calls another workflow |
| `status commit`         | W run lists, R jobs lists, a `git fetch` only if the commit is missing         | 1 log per deploy job, if its workflow deploys an input ref or calls another workflow |
| `status run`            | W run lists, R jobs lists from that run back, a `git fetch`                    | 1 log per deploy job, if its workflow deploys an input ref or calls another workflow |
| `watch`, `watch commit` | per look: W run lists, R jobs lists, a `git fetch`                             | 1 log per deploy job, if its workflow deploys an input ref or calls another workflow |
| `watch pr`              | per look: W run lists, R jobs lists, 1 for the pull request, a `git fetch`     | 1 log per deploy job, if its workflow deploys an input ref or calls another workflow |
| `list runs`             | W run lists                                                                    | none                                                    |
| `quota`                 | 2                                                                              | none                                                    |
| `update`                | 1                                                                              | none                                                    |
| anything else           | none                                                                           | none                                                    |

Jobs lists come in batches of 8, so R is rounded up to a multiple of 8. `status`,
`status pr`, `status commit` and the first look of a `watch` also read the jobs list
of each cancelled run newer than a target. `status pr` and `status commit` read more
runs for a target where the change is not deployed, to see if it was rolled back.

Per option and setting:

| Option or setting                  | Every time                                                                                   | Once                                                        |
|------------------------------------|----------------------------------------------------------------------------------------------|-------------------------------------------------------------|
| `-E`                               | decides which workflows are read, so W                                                       | none                                                        |
| one workflow, several environments | per environment: 1 deployments list + up to 20 statuses, to sort the runs                    | none                                                        |
| `deployments`                      | per environment: 1 deployments list + 1 status per deployment, up to 20. A watcher skips finished ones | none                                              |
| `syncBranches`                     | 1 per pull request listed that is not merged                                                 | 1 per merged pull request listed                            |
| `groupMergedCommits`               | none                                                                                         | 1 per merge whose subject names no pull request, back to the oldest change on the page. With `syncBranches`, also 1 per pull request whose branch is unknown |
| `verify`                           | 1 GET per address, to your server, not GitHub                                                | none                                                        |
| `--every`                          | decides how often a watch looks, default 60s                                                 | none                                                        |
| `-J, --json` on `status`           | fewer requests: the pending lists are left out                                               | none                                                        |
| `-A`, `--anyone`, `-D`             | none of their own. More commits listed means more for `syncBranches`, and a page further back in time means more for `groupMergedCommits` | none of their own |
| `-T`, `-S`                         | none                                                                                         | none                                                        |

A merge made outside a pull request names none in its subject, like "Merge branch
'production' into feature". So `groupMergedCommits` asks GitHub about each one,
because such a merge can still be the one that merged a pull request. Developers who
merge the main branch into their own branch make many of these. A first `status` then
asks about each merge since the oldest change on the page. Few changes a week means
a page that reaches far back, and more merges to ask about. `--skip` reads further
back, and `--json` asks about all of them because it lists every change.

More targets can cost more: the runs are read until every target is found. A repo
with no deploy workflows finds its environments in 1 deployments list + 1 status per
environment, on every command.

## Read-only

Deplyd never writes to GitHub and never changes your code. Git commands come from a
fixed list without `push` or `checkout`, and GitHub is only read with GET requests.
A `verify` address gets a GET without your GitHub token. Every run tests these
guards first, and refuses to start if they fail. This stops accidents, not someone
determined to get around them.

```
$ deplyd check

deplyd read-only self-check

  git verbs           PASS  13 allowed, none of them write: rev-parse, rev-list, log, show, merge-base, shortlog, cat-file, diff, status, cherry, ls-files, config, fetch
  write refusals      PASS  8 of 8 refused
  reads still work    PASS  5 of 5 allowed
  github routes       PASS  8 routes, all GET, all inside the repo
  version address     PASS  GET only, http or https, no GitHub token
```

The rest of its output lists where it writes. That is only on your own machine:

- `git fetch` updates your own remote-tracking refs, so the report is accurate.
  It sends nothing and cannot change a remote.
- its own files in your config directory: settings, watcher records and their
  logs, with old ones tidied away.
- `.deplyd.json` in the repo, but only when you put it there yourself.
- one file in this machine's startup folder, or a scheduled task, but only when
  you ask for it with `--at-login` or `--at-boot`.

## Limitations

- Deploys outside GitHub Actions are seen only through GitHub Deployments. A service
  that records none is invisible.
- Workflows that deploy a branch input or call another workflow need the run log, and
  GitHub deletes logs after the retention period. Past that the target is `UNCERTAIN`.
- One workflow serving several environments needs its jobs to declare `environment:`.
- Only the newest fifteen runs per workflow are looked at, and the walk stops after
  three in a row reveal no new target. The output says when that happens.
- `DEPLYD` means the commit shipped. A later commit rewriting the same lines is listed
  underneath rather than judged.

## Development

Dot-source the dev installer to put a build of the current tree on PATH for that
terminal only. Nothing is written to your profile or rc file.

```bash
. ./dev-install.sh        # . .\dev-install.ps1 on Windows
```

Each takes `--release`, `--persist` and `--revert` (`-Release`, `-Persist` and
`-Revert` in PowerShell). `--persist` installs for real, which is what testing the
uninstaller needs.

```bash
cargo test
```

The tests need no GitHub account or network.

Cutting a release is in [RELEASING.md](RELEASING.md).

## Licence

MIT, copyright Bertil Vossebelt.

Provided as-is, with no warranty and no obligation on me to maintain or support it.
Deciding whether it is safe to point at your repositories is your call.
