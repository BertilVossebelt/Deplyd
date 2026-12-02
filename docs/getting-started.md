# Getting started

This tutorial takes about five minutes. You install Deplyd, ask it what is deployed,
and check one change. The output below is a real run on the repo of these docs, which
deploys this site to GitHub Pages.

You need a repo that deploys through GitHub Actions or GitHub Deployments, and a clone
of it on your machine.

## 1. Install

Run the installer for your system.

**macOS and Linux**

```bash
curl -fsSL https://raw.githubusercontent.com/BertilVossebelt/Deplyd/main/install.sh | sh
```

**Windows**

```powershell
irm https://raw.githubusercontent.com/BertilVossebelt/Deplyd/main/install.ps1 | iex
```

The installer also installs the GitHub CLI if it is missing, and asks you to sign in.
Open a new terminal when it is done. [Install](install.md) has the other options.

## 2. Ask what is deployed

Go to your clone and run `deplyd status`:

```output
$ deplyd status --take 3

github-pages  ·  1 target

  DEPLOY  docs, README.md, .github/workflows/publish-docs.yml
  ✓ DEPLYD     208c22f  2026-12-02 00:07  fix(docs): updated gif path
    run        46766625684

deplyd changes  ·  BertilVossebelt  1-3 of 72

  2026-12-02 00:03  92e68d1  fix(docs): updated gif path
  2026-12-01 23:53  9c19df4  fix(workflows): add manual workflow trigger
  2026-12-01 23:33  aade16c  feat(docs): create index.md
  69 older  ·  --skip 3
```

Read it from the top:

- `github-pages` is the [environment](concepts.md#environment). This repo has one, so
  Deplyd picked it without `--environment`.
- `DEPLOY` is the only [target](concepts.md#target): the job that publishes the site.
  The paths after it are the files it covers.
- `✓ DEPLYD 208c22f` says the target runs commit `208c22f`, deployed by run
  `46766625684`.
- Under `deplyd changes` are your own changes that are live. `--take 3` limited the list
  to three.

## 3. Check one change

Now ask about one change. Use `status pr` with a pull request number, or `status commit`
with a commit:

```output
$ deplyd status commit 92e68d1

commit 92e68d16d  fix(docs): updated gif path

  DEPLOY    ✓ DEPLYD       in 208c22f
```

The change is live on `DEPLOY`, because it is in the deployed commit `208c22f`. The
command also printed the target block from step 2, left out here. It exits `1`, the
code for `DEPLYD`, so a script can use the answer too.

## 4. Wait for a deploy

Merge a change, then run `deplyd watch pr` with its number. Deplyd polls GitHub and
prints the deploy as it starts and succeeds. It stops the moment the change is live.

```bash
deplyd watch pr 412
```

## Next

- [Follow a change to production](follow-a-change.md) checks one change on staging and
  on production.
- [Fix a wrong report](fix-a-wrong-report.md) removes a job that is wrongly reported as a
  target.
- [Output](output.md) explains every line of a report.
- [Watch deploys](watching.md) shows how to keep a watch running in the background.
- [Correct the configuration](correct-configuration.md) helps when a target is missing or wrong.

[< README](../README.md)
