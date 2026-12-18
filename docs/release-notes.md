# Release notes

The changes in each Deplyd release that affect how you use it, newest first. Downloads
and checksums are on the [GitHub releases page](https://github.com/BertilVossebelt/Deplyd/releases).

<details markdown open>
<summary>0.14.0 · 2026-12-18</summary>

**Added**

- `--show-skipped` lists every skipped step of a target. See [Per target](output.md#per-target).
- Short names for `--sort` (`-O`), `--show-skipped` (`-K`), `--for` (`-U`) and `--every` (`-I`).
- `-H` is now the short name for `--help`, in capitals like the other flags. `-h` still works.

**Changed**

- A target with more than 3 skipped steps shows how many there are instead of their names, so `status` stays short.

</details>

<details markdown>
<summary>0.13.0 · 2026-12-17</summary>

**Added**

- An example hook, `hooks/linear.sh` and `hooks/linear.ps1`, that moves the Linear issues of each deployed change to Done. See [Set up hooks](hooks.md#linear).
- `--sort merged` lists the changes in `status` in the order they landed on the deployed branch, instead of by the date of their newest commit. `deplyd remember sort merged` makes it your default. See [History](commands.md#history).
- Each target in a `deploy.succeeded` event has a `state`: `deplyd`, `verified` or `uncertain`. See [Hook events](hook-events.md#what-a-deploy-shipped).

**Changed**

- The `changes` in a `deploy.succeeded` event are now only those by the author the watch follows, or by everyone with `--anyone`.
- A watch no longer sends `change.live` events. A `deploy.succeeded` event lists the changes the deploy brought in `targets`, and the terminal output prints them under the deploy. See [Hook events](hook-events.md#what-a-deploy-shipped).
- When the deploy before is not among the runs read, `previousCommit` and `changes` now come from the commit the watch saw on its last look, instead of `null`.
- A `deploy.succeeded` that hits the rate limit is sent on the next look, with its changes, instead of without them.

</details>

<details markdown>
<summary>0.12.1 · 2026-12-17</summary>

**Fixed**

- A deploy job in a workflow that a called workflow calls in turn is found again. Before, Deplyd skipped those runs and reported an older deploy. See [Targets](auto-configuration.md#targets).
- An `environment:` with an expression no longer drops the job as a deploy to another environment.
- A working directory that starts with an expression, like `${{ inputs.environment }}/src/api`, now gives the scope `src/api`. See [Scope](auto-configuration.md#scope).

</details>

<details markdown>
<summary>0.12.0 · 2026-12-04</summary>

**Added**

- `git config deplyd.remote upstream` makes Deplyd read and fetch another remote than `origin`, such as the original repo of a fork. See [Configuration](configuration.md#the-remote).

- Every verdict now comes with its reasons, in the report and in a `reasons` field in `--json`. See [All verdicts](all-verdicts.md#reasons).

**Changed**

- The verdicts form one scale: `VERIFIED`, `DEPLYD`, `LIKELY`, `UNCERTAIN`, `UNKNOWN`, `UNLIKELY` and `NOT DEPLYD`, plus `NOT COVERED`. A change gets the lowest verdict of its targets. See [Verdicts](verdicts.md#the-verdict).
- `REVERTED` and `NOT MERGED` are now `NOT DEPLYD`, with the reason. A pull request that is not found, or whose merge commit is not in your clone, is now `UNKNOWN`.
- The exit codes changed: `7` is now `LIKELY`, `8` `UNCERTAIN`, `9` `UNLIKELY` and `10` `UNKNOWN`. `4`, `5` and `6` are no longer used. Update scripts that check them. See [Scripting](scripting.md#exit-codes).
- The `uncertain` and `verified` fields are gone from the verdict in `--json`. `status` and `reasons` hold that now.
- A copy of a change is now plain `DEPLYD`. The `deplyd-as-copy` status and the `copy` field are gone from `--json`, so update scripts that match on them. See [Scripting](scripting.md#per-target).
- A newer run or a server on another commit only lowers a verdict when it disagrees with the deployed commit about the change, or when its commit is unknown. A failed step only lowers a verdict when the change is in the deployed commit.

**Fixed**

- A workflow that deploys rarely is no longer skipped when another workflow deploys often. Deplyd now stops reading per workflow.
- When the newest run of a target cannot be read, the verdict is now `LIKELY` or `UNLIKELY`. It was `DEPLYD` or `NOT DEPLYD` for the run before, without a warning.
- A target that was left out because it was not deployed in the runs read now makes the verdict `UNLIKELY`, as it can still hold the change.
- `watch pr` and `watch commit` no longer need an author, so they work on a CI runner without a git `user.name`.
- A watch now checks for newer queued, running or failed runs on every look, not only the first, so it exits with the same code as `status pr`.
- A target of which no run could be read, for example because GitHub deleted the logs, is now `UNKNOWN` with the reason. It was reported as not deployed in the runs read. See [All verdicts](all-verdicts.md).
- `watch pr` on a pull request that was closed without merging now stops at its first look, with `NOT DEPLYD`. See [Watching](watching.md#in-your-terminal).
- When `--for` runs out while a `watch pr` or `watch commit` waits for the rate limit, it now exits `8`, `UNCERTAIN`. It exited `2`.
- `status commit` with a commit that is not in your clone now gives `UNKNOWN`, exit code `10`, also with `--json`. It exited `2`.
- `"ignoreJobs": []` now ignores nothing. Leave the key out to keep the defaults. See [Configuration](configuration.md#keys).
- `deplyd update` now prints an install command that keeps your install folder, when you chose another one with `DEPLYD_INSTALL_DIR`.
- A `.ps1` hook that PowerShell's execution policy blocks now says how to allow it. See [Hooks](hooks.md).
- The text report printed `NOT MERGED` for a pull request that is not merged. It now prints `NOT DEPLYD`, with the reason, like `--json` and the exit code.

- A pull request whose merge commit is gone from the deploy, but whose branch got in through another merge, is now `DEPLYD`. This happens for example after a reset of `staging` to `production`. See [Verdicts](verdicts.md#the-verdict).
- The report no longer prints the `stopped after` line twice for a target that was rolled back.
- A revert of another commit with the same subject no longer makes a change count as reverted.
- A change that was reverted and then cherry-picked again with `-x` is now `DEPLYD`.

</details>

<details markdown>
<summary>0.11.0 · 2026-12-02</summary>

**Added**

- The docs are now a website: [bertilvossebelt.github.io/Deplyd](https://bertilvossebelt.github.io/Deplyd/).
- A job that uses an action with `deploy` or `deployment` in its name now counts as a target, like `easingthemes/ssh-deploy`. See [Auto-configuration](auto-configuration.md).

**Changed**

- A revert counts only for the targets whose files it undoes. A revert that undoes only some of a change's files in a target leaves that target `DEPLYD`, but uncertain, with a `partly reverted by` line. See [Verdicts](verdicts.md).
- The `example-hooks` folder is now called `hooks`. If you registered a hook from it, register it again from the new path.
- Detection is now called auto-configuration in the output and the docs.

**Fixed**

- A commit that came in through a merge that was later reverted is now `REVERTED`.
- A run with more than 100 jobs is now read to the last job.
- `status` now marks a change as reverted, also when 500 or more newer reverts follow its revert.
- A reverted copy is now found when newer commits quote its subject.
- `status` fills the page again when it hides sync pull requests.
- An `ignoreJobs` entry of several words, like `build-image`, now only matches those words in a row.
- `deplyd check` says "entries" for more than one startup item.

</details>

<details markdown>
<summary>0.10.1 · 2026-12-01</summary>

**Fixed**

- A revert that was itself reverted no longer counts as a revert, so the change counts as deployed again. See [Verdicts](verdicts.md).
- Deplyd now checks cherry-picked copies of a change for reverts. A reverted copy gives `REVERTED`.
- A verdict that depends on a failed git read is now `UNCERTAIN`.
- The report now shows doubts on a target deployed as a copy.
- The report warns when Deplyd could not check a copy for reverts.

</details>

<details markdown>
<summary>0.10.0 · 2026-11-30</summary>

**Added**

- `--look-back` (`-L`) sets how many runs of each deploy workflow Deplyd reads, at most 100. The default is 15.
- The `lookBack` setting in `.deplyd.json` sets how many runs Deplyd reads, for everyone who uses the repo. See [Configuration](configuration.md).
- Short flags `-R` for `--repo-path` and `-N` for `--anyone`.
- `deplyd remember` now also takes `take` and `skip`.

</details>

<details markdown>
<summary>0.9.4 · 2026-11-30</summary>

**Changed**

- Requests send the ETag of the previous response. A `watch` poll without changes no longer counts against the rate limit. See [API usage](api-usage.md#caching).

**Fixed**

- A target that was skipped in the newest runs is now found in older runs.
- `status` names the targets it left out because they did not deploy in the runs it read.

</details>

<details markdown>
<summary>0.9.3 · 2026-11-28</summary>

**Fixed**

- With `groupMergedCommits`, Deplyd asks GitHub for the pull request of a merge commit whose subject names none.

</details>

<details markdown>
<summary>0.9.2 · 2026-11-28</summary>

**Fixed**

- `groupMergedCommits` now also groups pull requests merged with the pull request title as the merge subject, like `Add export (#412)`.

</details>

<details markdown>
<summary>0.9.1 · 2026-11-28</summary>

**Changed**

- `--take` and `--skip` apply to `status` only.
- `list runs` takes `--environment`.
- Deplyd writes its own files in one step. On Unix, only their owner can read them.

**Fixed**

- The deploy pattern also matches a workflow name split into words, like `auto_deploy.yml` or `autoDeploy`.
- An environment joined to a deploy word, like `deployprod`, is now detected.
- Jobs that run a `docker://` image, or that are named as a deploy job, like `deploy-vercel`, are now found as deploys.
- Deplyd reads more workflow YAML, such as YAML anchors, values over several lines and files saved with a byte order mark.
- Re-runs are ordered by when their latest attempt started, not by when the first attempt was created.
- A failed read from GitHub or git no longer shows up as an empty result.
- Deplyd no longer overwrites `deplyd.settings.json` when it cannot parse the file, so your hooks stay.
- The installers keep a copy of your shell profile as `.deplyd-bak` the first time they change it.
- The uninstallers also remove at-login and at-boot watches.
- On Linux and macOS, at-login and at-boot watches now start when the path to `deplyd` has spaces or special characters.
- The example hooks pass event values to other commands safely.

</details>

<details markdown>
<summary>0.9.0 · 2026-11-28</summary>

**Added**

- `status run <id>` shows the changes a deploy run or deployment shipped, per target.
- `list runs` lists recent deploy runs and deployments, with the ID that `status run` takes.
- The `verify` setting checks a deploy against a version endpoint on your server. See [Verify against your server](verify.md).
- Deplyd reads deploys made outside of GitHub Actions, like Vercel's, from GitHub Deployments. The `deployments` setting picks which. See [Deploys outside of GitHub Actions](correct-configuration.md#deploys-outside-of-github-actions).
- The `groupMergedCommits` setting shows one row per pull request merged with a merge commit, instead of one row per commit.
- `status pr` and `status commit` say when a target had the change in an earlier deploy and no longer has it.
- A `deploy.succeeded` event has `targets`, with the changes the deploy shipped per target. See [Hook events](hook-events.md).
- `deplyd remember <default> reset` clears a default.
- `config` links to the `.deplyd.json` file.
- A Slack hook. See [Set up hooks](hooks.md#slack).
- The notification hook shows the Deplyd logo, and `deplyd.exe` has the logo as its icon.

**Changed**

- `--at-login` and `--at-boot` replace `--at-startup`. See [Watching](watching.md).
- `watch run` is now `watch start`.
- A watcher picks up hooks added or removed after it started.
- The example hooks name the target when a deploy links outside of GitHub.

</details>

<details markdown>
<summary>0.8.0 · 2026-11-19</summary>

**Added**

- The `syncBranches` setting leaves out squash-merged pull requests that sync one branch into another, like `main` into `staging`. See [Configuration](configuration.md#syncbranches).
- Hook events have `environment`, the environment the watch looks at.
- `config init` writes `syncBranches`, also when it is empty.

**Changed**

- In `status pr` and `status commit`, the rows under "changed after" link to their pull request or commit.

</details>

<details markdown>
<summary>0.7.0 · 2026-10-29</summary>

**Added**

- `watch restart` starts a background watcher again on the installed version, or every running watcher when you give no ID.
- The installers restart running watchers after an update.
- `watch run <id>` starts a watch that starts at boot now, without waiting for the next boot.

</details>

<details markdown>
<summary>0.6.2 · 2026-10-29</summary>

- Internal changes only.

</details>

<details markdown>
<summary>0.6.1 · 2026-10-29</summary>

**Added**

- `config` lists deploy workflows that no environment claims.

**Fixed**

- `status` lists changes that came in through a merge from another branch, like `main` merged into `staging`.

</details>

<details markdown>
<summary>0.6.0 · 2026-10-17</summary>

**Changed**

- Watches that start at startup show in `list watchers`, and `watch stop` stops them from starting.
- `watch startup enable` and `watch startup disable` are removed.

**Fixed**

- Hook events have `kind` as `deploy.started`, `deploy.succeeded`, `deploy.failed` and `change.live`, not as `deployStarted` and similar.

</details>

<details markdown>
<summary>0.5.4 · 2026-10-01</summary>

**Fixed**

- The Windows installer can now replace a `deplyd` that is running. Before, the install failed.

</details>

<details markdown>
<summary>0.5.3 · 2026-09-30</summary>

**Fixed**

- A watcher no longer reports every commit in the repository on its second look after the machine was off.
- A refused GitHub listing is no longer read as an empty one.

</details>

<details markdown>
<summary>0.5.2 · 2026-09-29</summary>

- Internal changes only.

</details>

<details markdown>
<summary>0.5.1 · 2026-09-29</summary>

**Fixed**

- Deplyd removes records of finished watchers after a month, and keeps the newest ten.
- The installer loads the new completions into the shell that ran it.
- On Windows, a background watcher no longer opens console windows when it runs hooks.

</details>

<details markdown>
<summary>0.5.0 · 2026-09-29</summary>

**Added**

- `watch --background` (`-B`) lets go of the terminal and keeps watching. See [Watching](watching.md).
- `watch --at-startup` also starts the watch when the machine starts.
- `list watchers`, `watch stop` and `watch log` show and control background watchers.
- Hooks: scripts that run on each watch event, with the event on stdin. `hooks add`, `hooks remove`, `hooks test` and `list hooks` manage them. See [Set up hooks](hooks.md).
- `deplyd quota` shows the remaining GitHub API rate limit.

**Changed**

- Every command stops when the rate limit is spent, instead of reporting on empty results.

</details>

<details markdown>
<summary>0.4.1 · 2026-09-28</summary>

**Added**

- The `targetJobs` setting adds a job as a target when Deplyd does not find it.

**Changed**

- Dates show in your own time zone.
- A target shows when it deployed, not when its commit was written.

**Fixed**

- Jobs that never deploy, like the gates and build jobs of a release pipeline, are no longer targets.

</details>

<details markdown>
<summary>0.4.0 · 2026-09-28</summary>

**Changed**

- Commands are grouped under `status`, `watch`, `list` and `config`. `pr`, `commit`, `authors`, `environments` and `init` are now `status pr`, `status commit`, `list authors`, `list environments` and `config init`.
- `watch pr` and `watch commit` replace `watch --pr` and `watch --commit`.
- Each command takes only the options it uses. An option on the wrong command is an error.
- A command line Deplyd cannot read names the part it did not understand, instead of printing the help.

</details>

<details markdown>
<summary>0.3.0 · 2026-09-26</summary>

**Added**

- `watch` prints deploys and changes going live as they happen. `--pr` and `--commit` stop it once that change is live, and `--for` after a set time. `--every` sets how often it looks.
- `--anyone` lists the changes of every author, with the author on each row.
- `--depth` (`-D`) sets how many commits back Deplyd reads per target. A capped count shows as `355+`.
- `update` checks for a newer release and prints the install command.
- `uninstall` prints the command that removes Deplyd from this machine.
- The installers take `--uninstall`, and `--purge` to also remove settings and cache. See [Install](install.md#uninstall).

**Changed**

- `--take` and `--skip` also page the pending changes.
- The installers stop when a download does not verify, instead of warning.

</details>

<details markdown>
<summary>0.2.1 · 2026-09-26</summary>

**Fixed**

- Running the completion setup again no longer adds a second copy to your shell profile.

</details>

<details markdown>
<summary>0.2.0 · 2026-09-26</summary>

**Added**

- `dp` as a short name for `deplyd`.
- Shell completion for both names.
- The installers add Deplyd to `PATH`, install the GitHub CLI when it is missing, offer to sign in, and set up completion.

**Changed**

- Deplyd is now a single Rust binary, and replaces the PowerShell version. The commands and the JSON output changed.

</details>

[< README](../README.md)
