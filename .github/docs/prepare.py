# Copies docs/ into the folder the site is built from, with the README as the home page.
# Links to files outside docs/ work on GitHub, so they are changed here to work on the site too.
import re
import shutil
from pathlib import Path

from callouts import convert_callouts
from terminal import convert_output_blocks

REPO_URL = "https://github.com/BertilVossebelt/Deplyd"
SOURCE = Path("docs")
TARGET = Path(".docs-build")
OUTSIDE_LINK = re.compile(r"\]\(\.\./([^)#]*)")
# Mermaid shrinks a wide diagram to the page width, text and all. At its own size it scrolls
# instead, and a smaller font than Mermaid's 16px keeps that size close to the body text.
MERMAID_NATURAL_SIZE = '```mermaid\n%%{init: {"flowchart": {"useMaxWidth": false}, "themeVariables": {"fontSize": "14px"}}}%%\n'


def main():
    shutil.rmtree(TARGET, ignore_errors=True)
    shutil.copytree(SOURCE, TARGET)

    for page in TARGET.glob("*.md"):
        markdown = page.read_text(encoding="utf-8")
        markdown = convert_output_blocks(markdown)
        markdown = convert_callouts(markdown)
        markdown = markdown.replace("```mermaid\n", MERMAID_NATURAL_SIZE)
        page.write_text(convert_outside_links(markdown), encoding="utf-8")

    # The README links into docs/ and to files beside it in the repo root.
    readme = Path("README.md").read_text(encoding="utf-8")
    readme = readme.replace("docs/", "")
    readme = readme.replace("](RELEASING.md)", "](../RELEASING.md)")
    # The README links to the site, and the site links back to the repo on the same line.
    repo_link = f"GitHub: [{REPO_URL.removeprefix('https://')}]({REPO_URL})"
    readme = re.sub(r"^Documentation: \[.*$", repo_link, readme, count=1, flags=re.MULTILINE)
    (TARGET / "index.md").write_text(convert_outside_links(readme), encoding="utf-8")


def convert_outside_links(markdown):
    return OUTSIDE_LINK.sub(lambda match: "](" + convert_outside_link(match[1]), markdown)


def convert_outside_link(path):
    if path == "README.md": return "index.md"

    kind = "tree" if path.endswith("/") else "blob"
    return f"{REPO_URL}/{kind}/main/{path}"


main()
