# Development

How to build Deplyd from this repository, the checks a change must pass, and how a
release goes out.

## A build on your PATH

Dot-source the dev installer to put a build of the current tree on PATH for that
current terminal only. Nothing is written to your profile or rc file.

**macOS and Linux**

```bash
. ./dev-install.sh
```

`dev-install.sh` takes these options:

| Option      | Description                                   |
|-------------|-----------------------------------------------|
| `--release` | build with the release profile                |
| `--persist` | install it for real, to test the uninstaller  |
| `--revert`  | undo `--persist`                              |

**Windows**

```powershell
. .\dev-install.ps1
```

`dev-install.ps1` takes these options:

| Option     | Description                                   |
|------------|-----------------------------------------------|
| `-Release` | build with the release profile                |
| `-Persist` | install it for real, to test the uninstaller  |
| `-Revert`  | undo `-Persist`                               |

## Toolchain

`rust-toolchain.toml` pins the Rust version, with `rustfmt` and `clippy`. rustup
installs it on the first build.

> [!NOTE]
> **Why pinned?**
> Part of the read-only guard is a clippy rule. A guard that passes with one
> compiler must not fail with another.

## Checks

CI runs these on every pull request. Run them before you push:

```bash
cargo test --workspace --all-targets
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
```

- The tests run on Linux, Windows and macOS. They need git, and no network or
  GitHub account. See [Tests](tests.md).
- A clippy warning fails the check. The rules in `clippy.toml` refuse starting a
  process, removing a file or moving a file outside the gateway, so this check is
  part of the read-only guard.

## Supply chain

> [!NOTE]
> **Why so strict about dependencies?**
> The read-only guard covers Deplyd's own code. Dependencies run with the same
> permissions and are not covered by it. So the tree is kept small, pinned by
> `Cargo.lock`, and checked for known vulnerabilities.

`cargo-deny` checks the dependency tree against [`deny.toml`](../deny.toml). It runs
each week, and when a change to `Cargo.lock` or `deny.toml` reaches `main`.

- A dependency with a known vulnerability, or a yanked version, fails the check.
  `deny.toml` lists no exceptions. To allow one, you add it to `deny.toml` with a
  reason.
- Only permissive licences are allowed, like MIT, Apache-2.0 and BSD.
- Crates come from crates.io only. Unknown registries and git sources fail.

## Releasing

To release Deplyd, change `version` in the workspace `Cargo.toml` and merge the change
to `main`.
[RELEASING.md](../RELEASING.md) explains what runs.

[< README](../README.md)
