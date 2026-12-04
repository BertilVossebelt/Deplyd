# Read-only

Deplyd was built for a project where the CI/CD pipeline could not be changed. There
was no access to the servers and no way to add a step to the deploy workflows. Still,
there had to be a quick and reliable way to tell if a change was live.

So Deplyd never writes to GitHub, never changes your code and installs nothing into
your repository. Git commands come from a
fixed list without `push` or `checkout`, and GitHub is only read with GET requests.
Deplyd sends a `verify` address a GET request without your GitHub token. Every run tests these
guards first, and refuses to start if they fail. This stops accidents, not someone
determined to get around them.

> [!NOTE]
> **Why enforce it in the build?**
> A promise in the code breaks with one careless line. The build enforces it in
> layers, so one mistake is not enough to break the promise:
>
> - The dangerous operations cannot be written. The gateway's git verbs have no
>   `push`, and its HTTP client takes no method.
> - Writing arguments to allowed verbs, like `fetch --prune`, are refused before
>   anything runs.
> - The linter and the dependency list keep processes and connections inside the
>   gateway.
> - Every run tests the guards first. A binary has no source to scan, so the
>   self-check runs the refusals compiled into it.
>
> The tests of these guards only assert that a dangerous call is refused. They never
> run the call to see what happens, because that would be the accident the guard
> exists to prevent.

`deplyd check` runs the same self-check and prints each guard:

```output
$ deplyd check

deplyd read-only self-check

  git verbs           PASS  11 allowed, none of them write: rev-parse, rev-list, log, show, merge-base, shortlog, diff, cherry, ls-files, config, fetch
  write refusals      PASS  10 of 10 refused
  reads still work    PASS  5 of 5 allowed
  github routes       PASS  8 routes, all GET, all inside the repo
  version address     PASS  GET only, http or https, no GitHub token
```

The rest of the `deplyd check` output lists where Deplyd writes. That is only on your own machine:

- `git fetch` updates your own remote-tracking refs, so the report is accurate.
  It sends nothing and cannot change a remote.
- its own files in your config directory (`%APPDATA%\deplyd` on Windows,
  `$XDG_CONFIG_HOME/deplyd` or `~/.config/deplyd` elsewhere): settings, watcher
  records and their logs. Deplyd deletes old records and logs of finished watchers.
- `.deplyd.json` in the repo, but only when you put it there yourself.
- a startup item, but only when you ask for it with `--at-login` or `--at-boot`: a
  file in the Startup folder or a scheduled task on Windows, a LaunchAgent on macOS,
  or a systemd user unit and its link on Linux. `--at-boot` on Linux also runs
  `loginctl enable-linger`.

[< README](../README.md)
