# Workflow YAML

Deplyd reads `.github/workflows` with its own YAML reader. It reads the parts of YAML
that workflows usually use, and refuses the rest with the file, the line and the reason.

> [!NOTE]
> **Why so strict?**
> A wrong reading of a workflow gives a wrong verdict, and nothing on screen shows
> the mistake. You can see a refusal and correct it. A refused workflow is listed in
> `deplyd config` and is not dropped silently, because a missing deploy workflow looks
> just like a repository that does not deploy.

## What it reads

- mappings and sequences, nested by indentation
- plain, single-quoted and double-quoted values
- comments, also after a value
- flow sequences and mappings on one line, like `[a, b]` and `{ a: 1 }`
- block values with `|` and `>`, also with `|-`, `>+` and similar
- anchors and aliases, like `&defaults` and `*defaults`
- Windows line endings and a byte order mark

A key that appears twice keeps its first value, as GitHub does.

## What it refuses

The reader refuses these forms of YAML, with the message it shows for each:

| YAML                                   | Refused as                                       |
|----------------------------------------|--------------------------------------------------|
| a `!!` tag, like `!!int 10`            | a YAML tag is not supported                      |
| a complex key, starting with `? `      | a complex mapping key is not supported           |
| `[` or `{` that closes on a later line | a flow sequence/mapping spanning lines is not supported |
| a second `---` document                | more than one YAML document                      |
| a line whose indent matches no line above | this line does not fit the indentation above it  |
| `*name` before `&name`                 | `*name` names no anchor defined above it         |
| nesting deeper than 64 levels          | nested more than 64 deep                         |

## A refused workflow

`deplyd config` lists a refused workflow under `Unreadable`. The other workflows are
still read.

```output
$ deplyd config --environment staging

Unreadable        deploy.yml: line 7: a YAML tag is not supported - timeout-minutes: !!int 10
                  These could not be parsed. Set scopes and environments in .deplyd.json to cover them.
```

To fix the workflow, rewrite that line in a form from [What it reads](#what-it-reads). If you
cannot change the workflow, describe its environments and scopes in
[`.deplyd.json`](configuration.md#deplydjson).

[< README](../README.md)
