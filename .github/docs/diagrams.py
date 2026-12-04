"""Draws the architecture diagrams as SVG files in the site's diagram colours, one light and one dark version each."""

from dataclasses import dataclass, field
from pathlib import Path
from xml.sax.saxutils import escape

OUTPUT_DIR = Path(__file__).parents[2] / "docs" / "images" / "diagrams"

# The colours Zensical uses for Mermaid diagrams, per colour scheme.
PALETTES = {
    "light": {
        "node_fill": "#526cfe1a",
        "node_stroke": "#526cfe",
        "text": "#36464e",
        "edge": "#36464e",
        "label_bg": "#ffffff",
        "icon": "#526cfe",
        "outside_fill": "#ffffff",
        "outside_stroke": "#000000de",
    },
    "dark": {
        "node_fill": "#526cfe1a",
        "node_stroke": "#526cfe",
        "text": "hsl(225, 20%, 80%)",
        "edge": "hsl(225, 20%, 80%)",
        "label_bg": "hsl(225, 15%, 5%)",
        "icon": "#526cfe",
        "outside_fill": "hsl(225, 15%, 5%)",  # the page background, so no blend shows
        "outside_stroke": "#ffffffd1",
    },
}

FONT = "Inter, -apple-system, BlinkMacSystemFont, Helvetica, Arial, sans-serif"
FONT_SIZE = 13
LINE_HEIGHT = 18
CHAR_WIDTH = 6.6
LABEL_FONT_SIZE = 12
LABEL_LINE_HEIGHT = 16
LABEL_CHAR_WIDTH = 6.1

BOX_WIDTH = 220
BOX_HEIGHT = 112
COLUMN_WIDTH = 250
ROW_HEIGHT = 240
MARGIN = 10
LABEL_PADDING = 4


@dataclass
class Box:
    name: str
    title: str
    kind: str
    description: str
    column: float
    row: float
    shape: str = "box"  # box, person, database, or for flows: step, decision or end
    external: bool = False
    third_party: bool = False  # a service run by another company, drawn with a dashed border
    own_width: float = None  # a width for this box only, instead of the diagram's box width
    height: float = BOX_HEIGHT
    width: float = BOX_WIDTH
    column_width: float = COLUMN_WIDTH
    margin: float = MARGIN
    row_height: float = ROW_HEIGHT

    @property
    def outside(self):
        """
        Whether the box stands outside the system the diagram is about: a person or another system.
        """
        return self.external or self.shape == "person"

    @property
    def x(self):
        return self.margin + self.column * self.column_width

    @property
    def y(self):
        return self.margin + self.row * self.row_height

    def point(self, side, offset=0):
        sides = {
            "top": (self.x + self.width / 2 + offset, self.y),
            "bottom": (self.x + self.width / 2 + offset, self.y + self.height),
            "left": (self.x, self.y + self.height / 2 + offset),
            "right": (self.x + self.width, self.y + self.height / 2 + offset),
        }
        return sides[side]


@dataclass
class Arrow:
    source: str
    target: str
    label: list
    source_side: str = "bottom"
    target_side: str = "top"
    source_offset: float = 0
    target_offset: float = 0
    both_ways: bool = False
    bend: str = "target"  # where a down arrow turns sideways: near the source or the target
    turn_gap: float = 30  # how far from the box a down arrow turns sideways
    label_shift: tuple = (0, 0)  # moves the label by hand when it collides with another
    label_y: float = None  # puts the label at this height instead of the computed one
    via: list = None  # corner points for an arrow that must take a set path
    label_at: tuple = None  # puts the label exactly here
    hops: list = None  # points where this arrow bridges over another line
    label_anchor: str = "middle"  # "start" or "end" puts the label right or left of the given point
    joins: bool = False  # ends on another arrow to the same target at the last via point, without a head of its own
    start_at: tuple = None  # starts on another arrow at this point, for a line that forks off it
    radius: float = 10  # the curve of each corner; JOIN_RADIUS matches a line that joins from the other side


@dataclass
class Diagram:
    name: str
    boxes: list
    arrows: list = field(default_factory=list)
    box_width: float = BOX_WIDTH
    column_width: float = COLUMN_WIDTH
    boundary: tuple = None  # a name and the boxes inside it, drawn as a dashed border
    boundary_right: float = None  # moves the right edge of the boundary, to make room for lines beside the boxes
    boundary_left: float = None  # moves the left edge of the boundary, for the same reason
    margin: float = MARGIN
    margin_right: float = None  # a smaller right margin, when nothing on that side needs the room
    boundary_name_right: bool = False  # puts the boundary's name in the bottom-right corner, when a line runs through the left one
    row_height: float = ROW_HEIGHT

    def __post_init__(self):
        for box in self.boxes:
            box.width = box.own_width or self.box_width
            box.column_width = self.column_width
            box.margin = self.margin
            box.row_height = self.row_height


def wrap(text, width):
    # Split on plain spaces only, so a non-breaking space keeps two words together.
    words = text.split(" ")
    lines = [""]
    for word in words:
        candidate = f"{lines[-1]} {word}".strip()
        if len(candidate) * CHAR_WIDTH > width and lines[-1]:
            lines.append(word)
        else:
            lines[-1] = candidate
    return lines


def text_line(x, y, content, colors, weight="normal", size=FONT_SIZE):
    return (
        f'<text x="{x}" y="{y}" text-anchor="middle" font-family="{FONT}" font-size="{size}" '
        f'font-weight="{weight}" fill="{colors["text"]}">{escape(content)}</text>'
    )


def draw_person_icon(x, y, colors):
    return (
        f'<circle cx="{x}" cy="{y + 5}" r="5" fill="{colors["icon"]}"/>'
        f'<path d="M{x - 9} {y + 21}c0-5.5 4-9 9-9s9 3.5 9 9z" fill="{colors["icon"]}"/>'
    )


def draw_outline(box, colors):
    fill, stroke = (colors["outside_fill"], colors["outside_stroke"]) if box.outside else (colors["node_fill"], colors["node_stroke"])
    style = f'fill="{fill}" stroke="{stroke}" stroke-width="1"'
    if box.third_party:
        style += ' stroke-dasharray="6 4"'
    if box.shape == "decision":
        cx, cy = box.x + box.width / 2, box.y + box.height / 2
        points = f"{cx},{box.y} {box.x + box.width},{cy} {cx},{box.y + box.height} {box.x},{cy}"
        return f'<polygon points="{points}" stroke-linejoin="round" {style}/>'
    if box.shape == "end":
        return f'<rect x="{box.x}" y="{box.y}" width="{box.width}" height="{box.height}" rx="{box.height / 2}" {style}/>'
    if box.shape != "database":
        return f'<rect x="{box.x}" y="{box.y}" width="{box.width}" height="{box.height}" rx="5" {style}/>'

    # A cylinder: a body with a curved bottom, and the ellipse of the lid on top.
    rx, ry = box.width / 2, 12
    left, right = box.x, box.x + box.width
    top, bottom = box.y + ry, box.y + box.height - ry
    body = f'<path d="M{left} {top}V{bottom}A{rx} {ry} 0 0 0 {right} {bottom}V{top}" {style}/>'
    lid = f'<ellipse cx="{box.x + rx}" cy="{top}" rx="{rx}" ry="{ry}" {style}/>'
    return body + lid


def draw_flow_box(box, colors):
    """
    Draws a step, decision or end of a flow: a bold title, if any, and its text, without a type.
    """
    parts = [draw_outline(box, colors)]
    center = box.x + box.width / 2
    text_width = box.width * 0.62 if box.shape == "decision" else box.width - 14
    lines = [(line, "bold") for line in ([box.title] if box.title else [])]
    lines += [(line, "normal") for line in wrap(box.description, text_width)] if box.description else []
    y = box.y + (box.height - len(lines) * LINE_HEIGHT) / 2
    for line, weight in lines:
        parts.append(text_line(center, y + 13, line, colors, weight=weight))
        y += LINE_HEIGHT
    return "".join(parts)


def draw_box(box, colors):
    if box.shape in ("step", "decision", "end"):
        return draw_flow_box(box, colors)
    parts = [draw_outline(box, colors)]
    center = box.x + box.width / 2
    description = wrap(box.description, box.width - 14)

    icon_height = 26 if box.shape == "person" else 0
    content_height = icon_height + 2 * LINE_HEIGHT + 8 + len(description) * LINE_HEIGHT
    y = box.y + (box.height - content_height) / 2
    if box.shape == "database":
        y += 6

    if box.shape == "person":
        icon_colors = {**colors, "icon": colors["outside_stroke"]} if box.outside else colors
        parts.append(draw_person_icon(center, y, icon_colors))
        y += icon_height

    parts.append(text_line(center, y + 13, box.title, colors, weight="bold"))
    parts.append(text_line(center, y + 13 + LINE_HEIGHT, f"[{box.kind}]", colors))
    y += 2 * LINE_HEIGHT + 8
    for line in description:
        parts.append(text_line(center, y + 13, line, colors))
        y += LINE_HEIGHT
    return "".join(parts)


def route(start, end, arrow):
    """
    Returns the points of an arrow with right angles between two box sides, and the point for its label.
    """
    (x1, y1), (x2, y2) = start, end
    vertical = arrow.source_side in ("top", "bottom")

    if vertical and x1 == x2:
        # Same height as the labels of bent arrows in this row, above the line where they turn.
        label_y = (y1 + y2 - arrow.turn_gap) / 2 if arrow.bend == "target" else (y1 + y2 + arrow.turn_gap) / 2
        return [start, end], (x1, label_y)
    if not vertical and y1 == y2:
        return [start, end], ((x1 + x2) / 2, y1)

    target_vertical = arrow.target_side in ("top", "bottom")
    if vertical and not target_vertical:
        return [start, (x1, y2), end], (x1, (y1 + y2) / 2)
    if not vertical and target_vertical:
        return [start, (x2, y1), end], (x2, (y1 + y2) / 2)

    if vertical:
        turn = y2 - arrow.turn_gap if arrow.bend == "target" else y1 + arrow.turn_gap
        points = [start, (x1, turn), (x2, turn), end]
        label = (x1, (y1 + turn) / 2) if arrow.bend == "target" else (x2, (turn + y2) / 2)
        return points, label

    turn = (x1 + x2) / 2
    return [start, (turn, y1), (turn, y2), end], (turn, (y1 + y2) / 2)


def draw_rounded_path(points, radius=10, last_radius=None):
    """
    Turns the corner points of an arrow into an SVG path with rounded corners.
    """
    path = f"M{points[0][0]} {points[0][1]}"
    corners = list(zip(points, points[1:], points[2:]))
    for index, (previous, corner, following) in enumerate(corners):
        if last_radius and index == len(corners) - 1:
            # The last stretch may be no longer than the curve, so a joining line ends where its curve does.
            before = step_towards(corner, previous, last_radius)
            after = step_towards(corner, following, last_radius, whole=True)
        else:
            before = step_towards(corner, previous, radius)
            after = step_towards(corner, following, radius)
        path += f"L{before[0]} {before[1]}Q{corner[0]} {corner[1]} {after[0]} {after[1]}"
    path += f"L{points[-1][0]} {points[-1][1]}"
    return path


def step_towards(origin, target, distance, whole=False):
    (ox, oy), (tx, ty) = origin, target
    length = abs(tx - ox) + abs(ty - oy)
    distance = min(distance, length if whole else length / 2)
    return (ox + (tx - ox) / length * distance, oy + (ty - oy) / length * distance)


def crosses_border(arrow, boxes, inside):
    """
    Whether an arrow runs between the system and something outside it; only those arrows are dashed.
    """
    return (arrow.source in inside) != (arrow.target in inside)


def draw_arrow(arrow, boxes, colors, inside):
    source, target = boxes[arrow.source], boxes[arrow.target]
    start = arrow.start_at or source.point(arrow.source_side, arrow.source_offset)
    end = target.point(arrow.target_side, arrow.target_offset)
    if arrow.joins:
        points, (lx, ly) = [start, *arrow.via], arrow.label_at or (0, 0)
    elif arrow.via:
        points, (lx, ly) = [start, *arrow.via, end], arrow.label_at or (0, 0)
    else:
        points, (lx, ly) = route(start, end, arrow)
    if arrow.label_at:
        lx, ly = arrow.label_at
    if arrow.label_y is not None:
        ly = arrow.label_y
    lx, ly = lx + arrow.label_shift[0], ly + arrow.label_shift[1]

    path = draw_rounded_path(points, radius=arrow.radius, last_radius=JOIN_RADIUS if arrow.joins else None)
    markers = "" if arrow.joins else 'marker-end="url(#head)"'
    if arrow.both_ways:
        markers += ' marker-start="url(#tail)"'
    dash = ' stroke-dasharray="6 4"' if crosses_border(arrow, boxes, inside) else ""
    parts = [f'<path d="{path}" fill="none" stroke="{colors["edge"]}" stroke-width="1"{dash} {markers}/>']
    for hx, hy in arrow.hops or []:
        # Cut the line at the crossing and bridge over the other line with a small half circle.
        parts.append(f'<rect x="{hx - 1.5}" y="{hy - 8}" width="3" height="16" fill="{colors["label_bg"]}"/>')
        parts.append(f'<path d="M{hx} {hy - 8}A8 8 0 0 1 {hx} {hy + 8}" fill="none" stroke="{colors["edge"]}" stroke-width="1"/>')

    if not arrow.label:
        return "".join(parts)
    width = max(len(line) for line in arrow.label) * LABEL_CHAR_WIDTH + 2 * LABEL_PADDING
    height = len(arrow.label) * LABEL_LINE_HEIGHT + 2 * LABEL_PADDING
    sideways = len(points) == 2 and points[0][1] == points[1][1]
    if sideways and not arrow.label_at:
        ly -= height / 2 + 8  # above a sideways line and its arrowhead, so both stay visible
    top = ly - height / 2
    left = {"start": lx, "end": lx - width}.get(arrow.label_anchor, lx - width / 2)
    parts.append(f'<rect x="{left}" y="{top}" width="{width}" height="{height}" fill="{colors["label_bg"]}"/>')
    for index, line in enumerate(arrow.label):
        parts.append(text_line(left + width / 2, top + LABEL_PADDING + 12 + index * LABEL_LINE_HEIGHT, line, colors, size=LABEL_FONT_SIZE))
    return "".join(parts)


BOUNDARY_PADDING = 25
JOIN_RADIUS = 18  # a wide curve where a line joins another, so the eye follows it down


def boundary_bottom(diagram, boxes):
    inside = [boxes[member] for member in diagram.boundary[1]]
    # Extra room below the boxes for the boundary's name.
    return max(box.y + box.height for box in inside) + BOUNDARY_PADDING + 30


def draw_boundary(diagram, boxes, colors, padding=BOUNDARY_PADDING):
    name, members = diagram.boundary
    inside = [boxes[member] for member in members]
    left = diagram.boundary_left or min(box.x for box in inside) - padding
    top = min(box.y for box in inside) - padding
    right = diagram.boundary_right or max(box.x + box.width for box in inside) + padding
    bottom = boundary_bottom(diagram, boxes)
    return (
        f'<rect x="{left}" y="{top}" width="{right - left}" height="{bottom - top}" rx="8" fill="none" '
        f'stroke="{colors["node_stroke"]}" stroke-width="1.5" stroke-dasharray="8 5"/>'
        f'<text x="{right - 10 if diagram.boundary_name_right else left + 10}" y="{bottom - 10}" '
        f'text-anchor="{"end" if diagram.boundary_name_right else "start"}" font-family="{FONT}" font-size="{FONT_SIZE}" '
        f'fill="{colors["node_stroke"]}">{escape(name)}</text>'
    )


def arrow_markers(colors):
    head = f'<path d="M1 1L10 5L1 9" fill="none" stroke="{colors["edge"]}" stroke-width="1.2"/>'
    return (
        "<defs>"
        f'<marker id="head" viewBox="0 0 10 10" refX="10" refY="5" markerWidth="13" markerHeight="13" orient="auto">{head}</marker>'
        f'<marker id="tail" viewBox="0 0 10 10" refX="10" refY="5" markerWidth="13" markerHeight="13" orient="auto-start-reverse">{head}</marker>'
        "</defs>"
    )


def render(diagram, colors):
    boxes = {box.name: box for box in diagram.boxes}
    width = max(box.x + box.width for box in diagram.boxes) + (diagram.margin_right or diagram.margin)
    lowest = max(box.y + box.height for box in diagram.boxes)
    if diagram.boundary:
        lowest = max(lowest, boundary_bottom(diagram, boxes))
    height = lowest + diagram.margin

    defs = arrow_markers(colors)
    border = draw_boundary(diagram, boxes, colors) if diagram.boundary else ""
    # The system's own boxes: the ones in the boundary, or else the ones that are not outside it.
    inside = set(diagram.boundary[1]) if diagram.boundary else {box.name for box in diagram.boxes if not box.outside}
    arrows = "".join(draw_arrow(arrow, boxes, colors, inside) for arrow in diagram.arrows)
    shapes = "".join(draw_box(box, colors) for box in diagram.boxes)
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" '
        f'viewBox="0 0 {width} {height}">{defs}{border}{arrows}{shapes}</svg>'
    )


@dataclass
class Participant:
    name: str
    title: str
    external: bool = False


@dataclass
class Message:
    source: str
    target: str
    label: object  # one line, or a list of lines
    reply: bool = False  # a reply is drawn dashed, like an answer to a call


@dataclass
class Note:
    over: str
    lines: list


@dataclass
class SequenceDiagram:
    name: str
    participants: list
    steps: list


SEQUENCE_SPACING = 152
SEQUENCE_BOX_WIDTH = 130
SEQUENCE_BOX_HEIGHT = 44


def render_sequence(diagram, colors):
    columns = {p.name: MARGIN + SEQUENCE_BOX_WIDTH / 2 + index * SEQUENCE_SPACING for index, p in enumerate(diagram.participants)}
    width = MARGIN * 2 + SEQUENCE_BOX_WIDTH + (len(diagram.participants) - 1) * SEQUENCE_SPACING

    # Each step takes the height its label or note needs, so nothing overlaps.
    steps = []
    cursor = MARGIN + SEQUENCE_BOX_HEIGHT + 12
    for step in diagram.steps:
        lines = step.lines if isinstance(step, Note) else (step.label if isinstance(step.label, list) else [step.label])
        text_height = len(lines) * LABEL_LINE_HEIGHT + 2 * LABEL_PADDING
        if isinstance(step, Note):
            y = cursor + 10 + text_height / 2
            cursor = y + text_height / 2 + 14
        elif step.source == step.target:
            y = cursor + 14
            cursor = y + max(text_height, 22)
        else:
            y = cursor + text_height + 4
            cursor = y + 14
        steps.append((step, y))
    bottom = cursor + 10
    height = bottom + MARGIN

    parts = []
    for participant in diagram.participants:
        x = columns[participant.name]
        fill, stroke = (colors["outside_fill"], colors["outside_stroke"]) if participant.external else (colors["node_fill"], colors["node_stroke"])
        parts.append(f'<line x1="{x}" y1="{MARGIN + SEQUENCE_BOX_HEIGHT}" x2="{x}" y2="{bottom}" stroke="{colors["edge"]}" stroke-width="1" stroke-dasharray="3 4" opacity="0.6"/>')
        parts.append(f'<rect x="{x - SEQUENCE_BOX_WIDTH / 2}" y="{MARGIN}" width="{SEQUENCE_BOX_WIDTH}" height="{SEQUENCE_BOX_HEIGHT}" rx="5" fill="{fill}" stroke="{stroke}"/>')
        parts.append(text_line(x, MARGIN + SEQUENCE_BOX_HEIGHT / 2 + 5, participant.title, colors, weight="bold"))

    for step, y in steps:
        if isinstance(step, Note):
            parts.append(draw_sequence_note(step, columns[step.over], y, colors, width - MARGIN))
            continue
        participants = {p.name: p for p in diagram.participants}
        parts.append(draw_sequence_message(step, columns, participants, y, colors))

    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">'
        f'{arrow_markers(colors)}{"".join(parts)}</svg>'
    )


def draw_label_block(x, y_bottom, lines, colors, anchor="middle"):
    """
    Draws the lines of a label on a background, with its bottom edge at the given height.
    """
    width = max(len(line) for line in lines) * LABEL_CHAR_WIDTH + 2 * LABEL_PADDING
    height = len(lines) * LABEL_LINE_HEIGHT + 2 * LABEL_PADDING
    left = x - width / 2 if anchor == "middle" else x
    top = y_bottom - height
    parts = [f'<rect x="{left}" y="{top}" width="{width}" height="{height}" fill="{colors["label_bg"]}"/>']
    for index, line in enumerate(lines):
        parts.append(text_line(left + width / 2, top + LABEL_PADDING + 12 + index * LABEL_LINE_HEIGHT, line, colors, size=LABEL_FONT_SIZE))
    return "".join(parts)


def draw_sequence_message(message, columns, participants, y, colors):
    x1, x2 = columns[message.source], columns[message.target]
    lines = message.label if isinstance(message.label, list) else [message.label]
    if x1 == x2:
        # A step inside one container: a small loop back to its own line, with the label next to it.
        loop = f"M{x1} {y - 6}h28q6 0 6 6v4q0 6 -6 6h-26"
        arrow = f'<path d="{loop}" fill="none" stroke="{colors["edge"]}" stroke-width="1" marker-end="url(#head)"/>'
        label_height = len(lines) * LABEL_LINE_HEIGHT + 2 * LABEL_PADDING
        return arrow + draw_label_block(x1 + 40, y + 2 + label_height / 2, lines, colors, anchor="start")
    crossing = participants[message.source].external != participants[message.target].external
    dash = ' stroke-dasharray="6 4"' if message.reply or crossing else ""
    line = f'<path d="M{x1} {y}L{x2} {y}" fill="none" stroke="{colors["edge"]}" stroke-width="1"{dash} marker-end="url(#head)"/>'
    return line + draw_label_block((x1 + x2) / 2, y - 3, lines, colors)


def draw_sequence_note(note, x, y, colors, right_edge):
    width = max(len(line) for line in note.lines) * LABEL_CHAR_WIDTH + 16
    height = len(note.lines) * LABEL_LINE_HEIGHT + 10
    left = min(x - width / 2, right_edge - width)
    top = y - height / 2
    parts = [f'<rect x="{left}" y="{top}" width="{width}" height="{height}" rx="4" fill="{colors["label_bg"]}" stroke="{colors["edge"]}" stroke-width="1"/>']
    for index, line in enumerate(note.lines):
        parts.append(text_line(left + width / 2, top + 5 + 12 + index * LABEL_LINE_HEIGHT, line, colors, size=LABEL_FONT_SIZE))
    return "".join(parts)


CONTEXT = Diagram(
    name="context",
    box_width=190,
    column_width=270,
    boxes=[
        Box("you", "You", "Person", "Asks if a change is live, or waits for a deploy.", 0.5, 0, shape="person"),
        Box("ci", "CI job", "Software system", "Waits for a deploy before the next step.", 1.5, 0, external=True),
        Box("clone", "Your git clone", "Git repository", "The repository you run Deplyd in.", 0, 1, external=True),
        Box("deplyd", "Deplyd", "Software system", "Tells you whether your changes are deployed.", 1, 1),
        Box("gh", "GitHub CLI", "Software system", "Holds your token, unless GITHUB_TOKEN is set.", 2, 1, external=True),
        Box("servers", "Your servers", "Software systems", "Tell Deplyd which commit they run.", 0, 2, external=True),
        Box("github", "GitHub API", "Software system", "Has the deploy runs, their logs and pull requests.", 1, 2, external=True, third_party=True),
        Box("hooks", "Your hooks", "Scripts", "React to watch events, such as a new deploy.", 2, 2, external=True),
    ],
    arrows=[
        Arrow("you", "deplyd", ["Runs"], target_offset=-40),
        Arrow("ci", "deplyd", ["Runs"], target_offset=40),
        Arrow("deplyd", "clone", ["[git]", "Reads and", "fetches"], source_side="left", target_side="right"),
        Arrow("deplyd", "gh", ["[CLI]", "Takes the", "token from"], source_side="right", target_side="left"),
        Arrow("deplyd", "servers", ["[HTTP]", "Asks which", "commit runs on"], source_offset=-50, bend="source"),
        Arrow("deplyd", "github", ["[HTTPS]", "Reads runs", "and PRs from"], bend="source"),
        Arrow("deplyd", "hooks", ["[stdin]", "Sends watch", "events to"], source_offset=50, bend="source"),
    ],
)

# The command and the watcher use the same outside systems: their lines join below the
# boundary into one line, which forks into the systems.
JOIN_Y = 480
FORK_Y = 520
DROP_LABEL_Y = 568
TRUNK_X = 381


def fork_to(target_x):
    return [(TRUNK_X, FORK_Y), (target_x, FORK_Y)]


FORK_START = (TRUNK_X, FORK_Y - 12)


CONTAINERS = Diagram(
    name="containers",
    box_width=130,
    column_width=145,
    margin=26,
    boundary=("Deplyd", ["command", "config", "watcher"]),
    boxes=[
        Box("you", "You", "Person", "Runs it from the command line.", 0, 0, shape="person"),
        Box("ci", "CI job", "Software system", "Runs Deplyd in a workflow.", 1, 0, external=True),
        Box("startup", "Startup item", "File or scheduled task", "Your system runs it at login or at boot.", 3.5172, 0, external=True, own_width=200),
        Box("command", "Command", "Container: Rust binary", "Runs once, such as deplyd status, and exits.", 0, 1.2, own_width=200),
        Box("config", "Config directory", "Container: files", "Settings, cache, records and logs.", 1.8966, 1.2, own_width=160),
        Box("watcher", "Watcher", "Container: Rust binary", "The same binary, detached, that keeps watching.", 3.5172, 1.2, own_width=200),
        Box("clone", "Your git clone", "Git repository", "The repo you run Deplyd in.", 0, 2.7909, external=True),
        Box("servers", "Your servers", "Software systems", "Tell Deplyd which commit they run.", 1, 2.7909, external=True),
        Box("github", "GitHub API", "Software system", "Has the runs, logs and PRs.", 2, 2.7909, external=True, third_party=True),
        Box("gh", "GitHub CLI", "Software system", "Holds your GitHub token.", 3, 2.7909, external=True),
        Box("hooks", "Your hooks", "Scripts", "React to watch events.", 4, 2.7909, external=True),
    ],
    arrows=[
        Arrow("you", "command", ["Runs"], source_offset=0, target_offset=-35),
        Arrow("ci", "command", [], via=[(236, 170), (91, 170), (91, 188)], joins=True),
        Arrow("command", "startup", ["Writes"], source_side="top", target_side="bottom", source_offset=40, target_offset=-50,
              via=[(166, 200), (586, 200)], label_at=(586, 170)),
        Arrow("command", "watcher", ["Starts in the background"], source_side="top", target_side="top", source_offset=80, target_offset=-70,
              via=[(206, 245), (566, 245)], label_at=(420, 245)),
        Arrow("startup", "watcher", ["Starts at", "login or boot"], label_at=(676, 214)),
        Arrow("command", "config", ["Reads and", "writes"], source_side="right", target_side="left"),
        Arrow("watcher", "config", ["Reads and", "writes"], source_side="left", target_side="right"),
        Arrow("command", "clone", ["[git]", "Reads and", "fetches"], via=fork_to(91), start_at=FORK_START, label_at=(91, DROP_LABEL_Y)),
        Arrow("command", "servers", ["[HTTP]", "Asks which", "commit runs on"], via=fork_to(236), start_at=FORK_START, label_at=(236, DROP_LABEL_Y)),
        Arrow("command", "github", ["[HTTPS]", "Reads runs", "and PRs from"], via=[(126, JOIN_Y), (TRUNK_X, JOIN_Y)], label_at=(TRUNK_X, DROP_LABEL_Y)),
        Arrow("command", "gh", ["[CLI]", "Takes the", "token from"], via=fork_to(526), start_at=FORK_START, label_at=(526, DROP_LABEL_Y)),
        Arrow("command", "hooks", ["[stdin]", "Sends", "events to"], via=fork_to(671), start_at=FORK_START, label_at=(671, DROP_LABEL_Y)),
        Arrow("watcher", "github", [], via=[(636, JOIN_Y), (TRUNK_X, JOIN_Y), (TRUNK_X, JOIN_Y + 18)], joins=True),
    ],
)

# The diagrams below place each box at an exact point: with a column width and row
# height of 1, a box's column and row are its x and y, minus the margin.
def at(x, y, margin):
    return x - margin, y - margin


COMPONENTS = Diagram(
    name="components",
    box_width=160,
    column_width=1,
    row_height=1,
    margin=26,
    boundary=("Deplyd binary", ["cli", "engine", "gateway"]),
    boundary_left=185,
    boxes=[
        Box("you", "You", "Person", "Runs it from the command line.", *at(211, 26, 26), shape="person"),
        Box("ci", "CI job", "Software system", "Runs Deplyd in a workflow.", *at(391, 26, 26), external=True),
        Box("cli", "CLI", "Component: deplyd", "Parses arguments, prints answers and runs watches.", *at(286, 226, 26), own_width=190),
        Box("engine", "Verdict engine", "Component: deplyd-core", "Reads the repo and GitHub, and decides the verdict.", *at(286, 426, 26), own_width=190),
        Box("gateway", "Gateway", "Component: deplyd-gateway", "Runs every process, request and file move.", *at(286, 626, 26), own_width=190),
        Box("hooks", "Your hooks", "Scripts", "React to watch events.", *at(576, 626, 26), external=True, own_width=130),
        Box("config", "Config directory", "Container: files", "Settings, cache, records and logs.", *at(26, 933, 26), external=True, own_width=130),
        Box("clone", "Your git clone", "Git repository", "The repo you run Deplyd in.", *at(171, 933, 26), external=True, own_width=130),
        Box("github", "GitHub API", "Software system", "Has the runs, logs and PRs.", *at(316, 933, 26), external=True, third_party=True, own_width=130),
        Box("servers", "Your servers", "Software systems", "Tell Deplyd which commit they run.", *at(461, 933, 26), external=True, own_width=130),
        Box("gh", "GitHub CLI", "Software system", "Holds your GitHub token.", *at(606, 933, 26), external=True, own_width=130),
    ],
    arrows=[
        Arrow("you", "cli", ["Runs"], target_offset=-40),
        Arrow("ci", "cli", ["Runs"], target_offset=40),
        Arrow("cli", "engine", ["Asks for verdicts", "and events"]),
        Arrow("engine", "gateway", ["Reads git and", "GitHub through"]),
        # The CLI also uses the gateway itself; its line joins the engine's above the gateway.
        Arrow("cli", "gateway", ["Runs checks,", "hooks and", "watchers via"], source_side="left",
              via=[(236, 282), (236, 604), (381, 604), (381, 620)], joins=True, label_at=(236, 443)),
        Arrow("gateway", "hooks", ["[stdin]", "Runs"], source_side="right", target_side="left"),
        Arrow("gateway", "github", ["[HTTPS]", "Sends GET", "requests to"], label_at=(381, 863)),
        Arrow("gateway", "config", ["[files]", "Writes and", "deletes in"], start_at=(381, 811), via=[(381, 823), (91, 823)], label_at=(91, 863)),
        # The engine reads its own files; its line joins the gateway's above the config directory.
        Arrow("engine", "config", ["[files]", "Reads and", "writes"], source_side="left", source_offset=30,
              via=[(91, 512), (91, 823)], joins=True, hops=[(236, 512)], label_at=(91, 660)),
        Arrow("gateway", "clone", ["[git]", "Reads and", "fetches"], start_at=(381, 811), via=[(381, 823), (236, 823)], label_at=(236, 863)),
        Arrow("gateway", "servers", ["[HTTP]", "Asks which", "commit runs on"], start_at=(381, 811), via=[(381, 823), (526, 823)], label_at=(526, 863)),
        Arrow("gateway", "gh", ["[CLI]", "Takes the", "token from"], start_at=(381, 811), via=[(381, 823), (671, 823)], label_at=(671, 863)),
    ],
)

CHECK = SequenceDiagram(
    name="check",
    participants=[
        Participant("cli", "CLI"),
        Participant("engine", "Verdict engine"),
        Participant("gateway", "Gateway"),
        Participant("github", "GitHub API", external=True),
        Participant("servers", "Your servers", external=True),
    ],
    steps=[
        Message("cli", "gateway", "1 Test the read-only guards"),
        Message("cli", "engine", "2 Build the context"),
        Message("cli", "gateway", "3 Get the token"),
        Message("cli", "engine", "4 Read the runs"),
        Message("engine", "gateway", "Read the runs"),
        Message("gateway", "github", ["[HTTPS] GET runs", "and deployments"]),
        Message("cli", "engine", "5 Build the targets"),
        Message("cli", "engine", "6 Verify"),
        Message("engine", "gateway", "Ask for the version"),
        Message("gateway", "servers", ["[HTTP] GET the", "verify endpoint"]),
        Message("cli", "engine", "7 Decide the verdict"),
        Message("engine", "gateway", ["Read the history", "with git"]),
        Message("cli", "cli", ["8 Print, or", "write JSON"]),
    ],
)

WATCH = Diagram(
    name="watch",
    column_width=1,
    row_height=1,
    margin=20,
    boxes=[
        Box("look", "", "", "Read runs, build targets", *at(20, 20, 20), shape="step", own_width=220, height=44),
        Box("compare", "", "", "Compare with the last snapshot", *at(20, 114, 20), shape="step", own_width=220, height=44),
        Box("print", "", "", "Print events, run the hooks", *at(20, 208, 20), shape="step", own_width=220, height=44),
        Box("done", "", "", "Stop asked, change live, or time up?", *at(10, 302, 20), shape="decision", own_width=240, height=110),
        Box("stop", "", "", "Stop", *at(70, 462, 20), shape="end", own_width=120, height=40),
        Box("wait", "", "", "Wait for the interval", *at(310, 335, 20), shape="step", own_width=180, height=44),
    ],
    arrows=[
        Arrow("look", "compare", []),
        Arrow("compare", "print", ["events"], label_y=183),
        Arrow("print", "done", []),
        Arrow("done", "stop", ["yes"], label_y=435),
        Arrow("done", "wait", ["no"], source_side="right", target_side="left"),
        Arrow("wait", "look", [], source_side="top", target_side="right", via=[(400, 42)]),
    ],
)

CLI = Diagram(
    name="cli",
    box_width=170,
    column_width=1,
    row_height=1,
    margin=26,
    margin_right=81,
    boundary=("CLI", ["command_line", "main", "commands", "terminal"]),
    boxes=[
        Box("you", "You", "Person", "Runs it from the command line.", *at(151, 26, 26), shape="person"),
        Box("ci", "CI job", "Software system", "Runs Deplyd in a workflow.", *at(391, 26, 26), external=True),
        Box("command_line", "command_line", "Folder", "Describes the commands and options.", *at(26, 226, 26)),
        Box("main", "main", "Module", "Opens the repo, GitHub and runs, then picks the command.", *at(286, 226, 26)),
        Box("commands", "commands", "Folder", "Runs each command, and the watch loop.", *at(286, 426, 26)),
        Box("terminal", "terminal", "Folder", "Colours, widths, links and messages.", *at(546, 426, 26)),
        Box("gateway", "Gateway", "Component: deplyd-gateway", "Runs git, requests, hooks and processes.", *at(141, 646, 26), external=True, own_width=190),
        Box("engine", "Verdict engine", "Component: deplyd-core", "Reads the repo and GitHub, and decides.", *at(411, 646, 26), external=True, own_width=190),
    ],
    arrows=[
        Arrow("you", "main", ["Runs"], target_offset=-40),
        Arrow("ci", "main", ["Runs"], target_offset=40),
        Arrow("main", "command_line", ["Parses", "options with"], source_side="left", target_side="right"),
        Arrow("main", "commands", ["Runs the", "command in"], label_y=382),
        Arrow("commands", "terminal", ["Prints", "with"], source_side="right", target_side="left"),
        Arrow("main", "gateway", ["Checks the guard", "and connects via"], source_side="left", source_offset=30,
              via=[(241, 312)], target_offset=5, label_at=(231, 500), label_anchor="end"),
        Arrow("main", "engine", ["Builds the context", "and targets with"], source_side="right", source_offset=30,
              target_side="right", via=[(771, 312), (771, 702)], label_at=(601, 296)),
        Arrow("commands", "gateway", ["Runs hooks and", "watchers via"], source_offset=-70, target_offset=65,
              label_at=(309, 592), label_anchor="start"),
        Arrow("commands", "engine", ["Asks for verdicts", "and events"], source_offset=40, target_offset=-95,
              label_at=(419, 592), label_anchor="start"),
    ],
)

ENGINE = Diagram(
    name="verdict-engine",
    box_width=180,
    column_width=1,
    row_height=1,
    margin=26,
    boundary=("Verdict engine", ["repository", "github", "deciding", "lists", "watching"]),
    boxes=[
        Box("repository", "Reading the repo", "Folders", "workflows/, settings/, git/, command_context", *at(286, 26, 26)),
        Box("github", "Reading GitHub", "Folder", "github/", *at(26, 226, 26)),
        Box("deciding", "Deciding", "Folders", "targets/, verdict/", *at(286, 226, 26)),
        Box("lists", "Change lists", "Folder", "change_lists/", *at(26, 426, 26)),
        Box("watching", "Watching", "Folder", "watching/", *at(546, 426, 26)),
        Box("cli", "CLI", "Component: deplyd", "Prints what the engine returns.", *at(286, 646, 26), external=True),
    ],
    arrows=[
        Arrow("repository", "github", ["context"], source_side="left", target_side="top"),
        Arrow("repository", "deciding", ["context,", "git reads"]),
        Arrow("github", "deciding", ["runs, jobs,", "logs"], source_side="right", target_side="left"),
        Arrow("github", "lists", ["pull requests"]),
        Arrow("deciding", "lists", ["targets"], source_offset=-40, target_side="right"),
        Arrow("deciding", "cli", ["verdicts"], label_y=520),
        Arrow("lists", "cli", ["rows"], target_side="left", label_at=(116, 620)),
        Arrow("watching", "cli", ["snapshots", "and events"], target_side="right", both_ways=True, label_at=(636, 620)),
    ],
)

GATEWAY = Diagram(
    name="gateway",
    box_width=190,
    column_width=1,
    row_height=1,
    margin=26,
    boundary=("Gateway", ["requests", "selfcheck", "git", "files", "hook", "process"]),
    boxes=[
        Box("web", "Web services", "Software systems", "The GitHub API, and your verify endpoints.", *at(26, 26, 26), external=True),
        Box("gh", "GitHub CLI", "Program", "Gives Deplyd your token.", *at(286, 26, 26), external=True),
        Box("clone", "Your git clone", "Git repository", "The repository you run Deplyd in.", *at(546, 26, 26), external=True),
        Box("requests", "Requests", "Modules", "github_api_requests, find_github_token, request_version_endpoint", *at(26, 246, 26)),
        Box("selfcheck", "Self-check", "Module", "check_the_guard", *at(286, 246, 26)),
        Box("git", "Git", "Module", "read_only_git", *at(546, 246, 26)),
        Box("files", "Files", "Modules", "write_own_files, remove_finished_watcher", *at(26, 446, 26)),
        Box("hook", "Hooks", "Module", "run_hook_program", *at(286, 446, 26)),
        Box("process", "Processes", "Modules", "wait_for_process, start_detached, start_at_boot", *at(546, 446, 26)),
        Box("config", "Config directory", "Container: files", "Settings, cache, records and logs.", *at(26, 706, 26), external=True),
        Box("hooks", "Your hooks", "Scripts", "React to watch events.", *at(286, 706, 26), external=True),
        Box("programs", "Programs", "Processes", "deplyd, kill, taskkill, schtasks, loginctl", *at(546, 706, 26), external=True),
    ],
    arrows=[
        Arrow("requests", "web", ["[HTTPS]", "GETs from"], source_side="top", target_side="bottom", source_offset=-40, target_offset=-40, label_at=(81, 180)),
        Arrow("requests", "gh", ["[CLI] Takes the token from"], source_side="top", target_side="bottom", source_offset=40,
              via=[(161, 168), (381, 168)], label_at=(271, 168)),
        Arrow("selfcheck", "requests", ["Tests"], source_side="left", target_side="right"),
        Arrow("selfcheck", "git", ["Tests"], source_side="right", target_side="left"),
        Arrow("git", "clone", ["[git]", "Reads, fetches"], source_side="top", target_side="bottom", label_at=(641, 180)),
        Arrow("git", "process", ["Limits", "time with"]),
        Arrow("hook", "process", ["Limits", "time with"], source_side="right", target_side="left"),
        Arrow("files", "config", ["Writes and", "deletes"], label_y=660),
        Arrow("hook", "hooks", ["[stdin]", "Runs"], label_y=660),
        Arrow("process", "programs", ["Starts and", "stops"], label_y=660),
    ],
)

SANDBOX = Diagram(
    name="sandbox",
    box_width=190,
    column_width=1,
    row_height=1,
    margin=10,
    boxes=[
        Box("fixture", "Fixture", "Folder", "A cut-down repository in tests/fixtures.", *at(10, 10, 10)),
        Box("code", "Code under test", "Rust", "The engine or the binary, running for real.", *at(270, 10, 10)),
        Box("sandbox", "Sandbox", "Git repository", "A real repository in a temp directory.", *at(10, 210, 10)),
        Box("remote", "Any remote", "Git remote", "A repository outside the sandbox.", *at(270, 210, 10), external=True),
        Box("stub", "Stub GitHub", "Test double", "Answers the gateway's routes with fixed JSON.", *at(530, 210, 10)),
    ],
    arrows=[
        Arrow("fixture", "sandbox", ["Is copied", "into"], source_offset=-40, target_offset=-40, label_y=151),
        Arrow("code", "sandbox", ["Runs git in"], source_offset=-50, target_offset=40, bend="source"),
        Arrow("code", "remote", ["Cannot reach"], label_y=151),
        Arrow("code", "stub", ["Sends", "requests to"], source_offset=50, bend="source"),
    ],
)

VERDICT_STEPS = Diagram(
    name="verdict-steps",
    column_width=1,
    row_height=1,
    margin=20,
    boxes=[
        Box("runs", "", "", "Deploy runs", *at(20, 20, 20), shape="end", own_width=180, height=44),
        Box("change", "", "", "Your change", *at(240, 20, 20), shape="end", own_width=180, height=44),
        Box("commit", "Deployed commit", "", "per target", *at(20, 104, 20), shape="step", own_width=180, height=56),
        Box("state", "Target state", "", "how far Deplyd trusts it", *at(20, 200, 20), shape="step", own_width=180, height=56),
        Box("verdict", "Verdict", "", "per target, then overall", *at(60, 296, 20), shape="step", own_width=320, height=56),
    ],
    arrows=[
        Arrow("runs", "commit", []),
        Arrow("commit", "state", []),
        Arrow("state", "verdict", [], target_offset=-110),
        Arrow("change", "verdict", [], target_offset=110),
    ],
)

TARGET_STATE = Diagram(
    name="target-state",
    column_width=1,
    row_height=1,
    margin=20,
    boxes=[
        Box("run", "", "", "Successful deploy run that finished last", *at(30, 20, 20), shape="end", own_width=200, height=44),
        Box("doubt", "", "", "Anything that casts doubt?", *at(20, 104, 20), shape="decision", own_width=220, height=100),
        Box("uncertain", "", "", "UNCERTAIN", *at(300, 134, 20), shape="end", own_width=140, height=40),
        Box("verify", "", "", "Does the server confirm the commit?", *at(20, 254, 20), shape="decision", own_width=220, height=100),
        Box("verified", "", "", "VERIFIED", *at(300, 284, 20), shape="end", own_width=140, height=40),
        Box("deplyd", "", "", "DEPLYD", *at(60, 434, 20), shape="end", own_width=140, height=40),
    ],
    arrows=[
        Arrow("run", "doubt", []),
        Arrow("doubt", "uncertain", ["yes"], source_side="right", target_side="left"),
        Arrow("doubt", "verify", ["no"], label_y=229),
        Arrow("verify", "verified", ["yes"], source_side="right", target_side="left"),
        Arrow("verify", "deplyd", ["no verify set,", "or no answer"], label_y=384),
    ],
)

VERDICT = Diagram(
    name="verdict",
    column_width=1,
    row_height=1,
    margin=20,
    boxes=[
        Box("ancestor", "", "", "Is the change an ancestor of the deployed commit?", *at(20, 20, 20), shape="decision", own_width=200, height=110),
        Box("branch", "", "", "Is its merged branch an ancestor?", *at(20, 180, 20), shape="decision", own_width=200, height=110),
        Box("copy", "", "", "Is a copy there, cherry-picked or rebased?", *at(20, 340, 20), shape="decision", own_width=200, height=110),
        Box("out", "", "", "Not in it", *at(50, 533, 20), shape="step", own_width=140, height=44),
        Box("revert", "", "", "Reverted before the deployed commit?", *at(250, 500, 20), shape="decision", own_width=200, height=110),
        Box("in", "", "", "In it", *at(510, 533, 20), shape="step", own_width=140, height=44),
        Box("doubt", "", "", "Any doubts?", *at(250, 680, 20), shape="decision", own_width=200, height=100),
        Box("clean", "", "", "VERIFIED, DEPLYD or NOT DEPLYD", *at(20, 880, 20), shape="end", own_width=200, height=40),
        Box("likely", "", "", "LIKELY or UNLIKELY", *at(250, 880, 20), shape="end", own_width=200, height=40),
        Box("uncertain", "", "", "UNCERTAIN", *at(480, 880, 20), shape="end", own_width=200, height=40),
    ],
    arrows=[
        Arrow("ancestor", "branch", ["no"], label_y=155),
        Arrow("branch", "copy", ["no"], label_y=315),
        Arrow("copy", "out", ["no"], label_y=491),
        # Each yes leads to the revert check; the later ones join the first line.
        Arrow("ancestor", "revert", ["yes"], source_side="right", via=[(350, 75)], label_at=(285, 75)),
        Arrow("branch", "revert", ["yes"], source_side="right", via=[(350, 235), (350, 253)], joins=True, label_at=(285, 235)),
        Arrow("copy", "revert", ["yes"], source_side="right", via=[(350, 395), (350, 413)], joins=True, label_at=(285, 395)),
        Arrow("revert", "out", ["yes"], source_side="left", target_side="right"),
        Arrow("revert", "in", ["no"], source_side="right", target_side="left"),
        Arrow("out", "doubt", [], via=[(120, 645), (350, 645)], radius=18),
        Arrow("in", "doubt", [], via=[(580, 645), (350, 645), (350, 663)], joins=True),
        Arrow("doubt", "likely", ["missing", "information"], label_y=845),
        Arrow("doubt", "clean", ["none"], start_at=(350, 798), via=[(350, 810), (120, 810)], label_at=(120, 845)),
        Arrow("doubt", "uncertain", ["a conflict"], start_at=(350, 798), via=[(350, 810), (580, 810)], label_at=(580, 845)),
    ],
)

DIAGRAMS = [CONTEXT, CONTAINERS, COMPONENTS, CHECK, WATCH, CLI, ENGINE, GATEWAY, SANDBOX, VERDICT_STEPS, TARGET_STATE, VERDICT]


def main():
    OUTPUT_DIR.mkdir(parents=True, exist_ok=True)
    for diagram in DIAGRAMS:
        for scheme, colors in PALETTES.items():
            path = OUTPUT_DIR / f"{diagram.name}-{scheme}.svg"
            renderer = render_sequence if isinstance(diagram, SequenceDiagram) else render
            path.write_text(renderer(diagram, colors), encoding="utf-8")
            print(f"Wrote {path.name}")


if __name__ == "__main__":
    main()
