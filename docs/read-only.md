# Read-only

Deplyd was built for a project where the CI/CD pipeline could not be changed. There
was no access to the servers and no way to add a step to the deploy workflows. Still,
there had to be a quick and reliable way to tell if a change was live.

So Deplyd never writes to GitHub, never changes your code and installs nothing into
your repository. Git commands come from a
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
- its own files in your config directory (`%APPDATA%\deplyd` on Windows,
  `$XDG_CONFIG_HOME/deplyd` or `~/.config/deplyd` elsewhere): settings, watcher
  records and their logs. Old ones are cleaned up.
- `.deplyd.json` in the repo, but only when you put it there yourself.
- one file in this machine's startup folder, or a scheduled task, but only when
  you ask for it with `--at-login` or `--at-boot`.

[< README](../README.md)
