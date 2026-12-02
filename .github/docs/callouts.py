# Turns GitHub's note blocks into the site's callout boxes, so a "why" note renders on both.
#
#   > [!NOTE]
#   > **Why the GitHub CLI?**
#   > The rest of the note.
#
# becomes a "question" box titled "Why the GitHub CLI?" on the site.
import re

NOTE = re.compile(r"^> \[!NOTE\]\n> \*\*(.+?)\*\*\n((?:>.*\n?)*)", re.MULTILINE)


def convert_callouts(markdown):
    return NOTE.sub(lambda match: convert_callout(match[1], match[2]), markdown)


def convert_callout(title, body):
    lines = [line[2:] if line.startswith("> ") else "" for line in body.rstrip("\n").split("\n")]
    indented = "\n".join("    " + line if line else "" for line in lines)
    return f'!!! question "{title}"\n\n{indented}\n'
