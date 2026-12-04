# Colours the ```output blocks of the docs the way deplyd colours them in a terminal (see terminal/colours_and_glyphs.rs).
import html
import re

OUTPUT_BLOCK = re.compile(r"^```output\n(.*?)^```$", re.MULTILINE | re.DOTALL)
DATE = re.compile(r"\d{4}-\d\d-\d\d \d\d:\d\d")
STATE = re.compile(r"([+✓]) (DEPLYD|VERIFIED)|(!) (UNCERTAIN|LIKELY|UNLIKELY|UNKNOWN|NOT COVERED)|([x✗]) (NOT DEPLYD)")
CHECK = re.compile(r"\b(PASS|FAIL)\b")
ENVIRONMENT = re.compile(r"^(.*)  [-·]  (\d+ targets?)$")
CHANGES = re.compile(r"^(deplyd changes  [-·]  .*?)  (\d+-\d+ of \d+\+?)$")
FIELD = re.compile(r"^(  |    )(run|deployment|skipped|pending|merge)(\s+)(.*)$")
LABELLED = re.compile(r"^  (\S+)(\s+)(.*)$")
CONTINUATION = re.compile(r"^(\s{10,})(.*)$")
OLDER = re.compile(r"^  \d+ older\b")

FIELD_STYLES = {"run": "dim", "deployment": "dim", "merge": "dim", "skipped": "warn", "pending": "warn"}
STATE_STYLES = {"+": "ok", "✓": "ok", "!": "warn", "x": "bad", "✗": "bad"}


def convert_output_blocks(markdown):
    return OUTPUT_BLOCK.sub(lambda match: convert_output_block(match[1]), markdown)


def convert_output_block(text):
    lines = []
    previous_style = "dim"
    for line in text.rstrip("\n").split("\n"):
        field = FIELD.match(line)
        if field: previous_style = FIELD_STYLES[field[2]]
        lines.append(convert_line(line, previous_style))

    body = "\n".join(lines)
    return f'<pre class="terminal"><code>{body}</code></pre>\n'


def convert_line(line, previous_style):
    if line == "": return ""
    if line.startswith("$ "): return span("dim", "$") + " " + escape(line[2:])

    # Lines without indent are headings.
    if not line.startswith(" "):
        environment = ENVIRONMENT.match(line)
        if environment: return span("dim", line)

        changes = CHANGES.match(line)
        if changes: return span("title", changes[1]) + "  " + span("dim", changes[2])

        return span("title", line)

    field = FIELD.match(line)
    if field:
        key = span("dim", field[2])
        value = span(FIELD_STYLES[field[2]], field[4])
        return field[1] + key + field[3] + value

    continuation = CONTINUATION.match(line)
    if continuation: return continuation[1] + span(previous_style, continuation[2])

    if STATE.match(line.lstrip()): return convert_states(line)
    if DATE.match(line.lstrip()): return convert_dates(line)
    if OLDER.match(line): return span("dim", line)

    labelled = LABELLED.match(line)
    if labelled: return convert_labelled_line(labelled[1], labelled[2], labelled[3])

    return convert_states(line)


def convert_labelled_line(label, gap, rest):
    # A label with neither a state nor a date in front of it is a target heading with its paths.
    is_verdict = STATE.match(rest) is not None
    is_heading = not is_verdict and not DATE.match(rest) and not CHECK.search(rest)

    if is_heading: return "  " + span("bold", label) + gap + span("dim", rest)
    if is_verdict: return "  " + span("bold", label) + gap + convert_states(rest)
    return "  " + escape(label) + gap + convert_states(rest)


def convert_states(text):
    pieces = []
    position = 0
    for match in STATE.finditer(text):
        pieces.append(convert_dates(text[position:match.start()]))
        pieces.append(convert_state(match))
        position = match.end()

    for match in CHECK.finditer(text[position:]):
        pieces.append(convert_dates(text[position:position + match.start()]))
        style = "ok" if match[1] == "PASS" else "bad"
        pieces.append(span(style, match[1]))
        position += match.end()

    pieces.append(convert_dates(text[position:]))
    return "".join(pieces)


def convert_state(match):
    glyph = match[1] or match[3] or match[5]
    word = match[2] or match[4] or match[6]
    return span(STATE_STYLES[glyph], f"{glyph} {word}")


def convert_dates(text):
    pieces = []
    position = 0
    for match in DATE.finditer(text):
        pieces.append(escape(text[position:match.start()]))
        pieces.append(span("dim", match[0]))
        position = match.end()

    pieces.append(escape(text[position:]))
    return "".join(pieces)


def span(style, text):
    return f'<span class="term-{style}">{escape(text)}</span>'


def escape(text):
    return html.escape(text, quote=False)
