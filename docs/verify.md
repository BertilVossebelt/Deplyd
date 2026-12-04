# Verify against your server

A deploy run that succeeded does not prove the server runs the new commit. Nothing
outside the server can prove the process actually restarted. When your server reports
which commit it runs, Deplyd can check it, and a target that matches becomes
`VERIFIED`.

## Steps

1. Make the server report which commit it runs, at an address Deplyd can reach. A JSON
   response or plain text both work. The commit may sit inside other text, like
   `0.2.829+b23de9a393`, and may be short.
2. Add a `verify` entry for the target to `.deplyd.json`:

    ```json
    {
      "verify": [
        {
          "environment": "production",
          "target": "API",
          "url": "https://api.example.com/version",
          "field": "build.commit"
        }
      ]
    }
    ```

    `field` is the dotted path to the commit in a JSON response. Leave it out for a
    plain text response. [Configuration](configuration.md#verify) lists every field.

3. Run `deplyd status`. The target shows `VERIFIED` when the server names the deployed
   commit.

Deplyd sends each address a GET request, without your GitHub token.

> [!NOTE]
> **Why without the token?**
> Anyone who can change `.deplyd.json` chooses where this request goes. So the
> request goes out through a separate client that never holds the GitHub token, and
> with GET only.

## What the result means

The table shows what the target becomes for each answer from the server.

| Server says                  | Target                                      |
|------------------------------|---------------------------------------------|
| the deployed commit          | `VERIFIED`, unless something else makes it `UNCERTAIN` |
| another commit               | `UNCERTAIN`                                 |
| nothing, because it cannot be reached | stays `DEPLYD`, and the report says why |

With `verify` set on every target, a script can accept only exit code `0`. See
[Exit codes](scripting.md#exit-codes).

[< README](../README.md)
