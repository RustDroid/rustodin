#!/usr/bin/env python3
"""Generates every Rustodin brand asset from one set of shapes.

The helm, the wordmark and the palette live here once, so the logo, banner,
footer, dividers and buttons can never drift apart. Standard library only:

    python3 scripts/branding.py            # rewrite assets/
    python3 scripts/branding.py --check    # fail if assets/ is out of date (CI)
    python3 scripts/branding.py --raster   # also PNG/ICO/ICNS (rsvg-convert, Pillow)

Text is drawn as paths because GitHub renders SVGs inside <img>, where web
fonts are not available.
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"

INK = "#0D1117"
VIOLET = "#8B5CF6"
SKY = "#38BDF8"
ICE = "#F0F6FC"
RUST = "#F74C00"
GREY = "#8B949E"

# --- The mark -------------------------------------------------------------
# A Norse helm seen from the front, on a 256 x 256 grid. The left eye is lit.
# Odin gave the other one away: here a lightning bolt stands in its place.
DOME = "M128 8C82 22 47 58 44 110H212C209 58 174 22 128 8Z"
GUARD = (
    "M36 119H220V140L212 190L170 248L150 166H143L129 238L115 184L102 190L86 248"
    "L44 190L36 140Z"
)
EYE_SOCKET = "M58 138L114 150L107 176L76 172Z"
EYE = "M70 146.500L104 153.800L100.500 167.800L81 165.300Z"
BOLT = "M194 34L142 134H170L150 232L222 112H190L218 34Z"
# Circuit traces rise from the brow band, each ending in a solder pad.
TRACES = ("M64 112V94L78 80V72", "M88 112V88L108 68V52", "M112 112V96")
PADS = ((78, 68), (108, 47), (112, 91))


def helm(prefix: str, body: str, eye: str = SKY, bolt: str = RUST, traces: bool = True) -> str:
    """Returns the mark. `body` is a paint, `prefix` keeps ids unique per file."""
    engraving = ""
    if traces:
        lines = "".join(f'<path d="{d}"/>' for d in TRACES)
        dots = "".join(f'<circle cx="{x}" cy="{y}" r="7.500"/>' for x, y in PADS)
        engraving = (
            f'<g fill="none" stroke="#000" stroke-width="5.500">{lines}</g><g fill="#000">{dots}</g>'
        )
    return f"""<mask id="{prefix}-cut" maskUnits="userSpaceOnUse" x="0" y="0" width="256" height="256">
    <path d="{DOME}{GUARD}" fill="#fff"/>
    <path d="{EYE_SOCKET}" fill="#000"/>
    <path d="M208 40H240V118H190Z" fill="#000"/>
    <path d="{BOLT}" fill="#000" stroke="#000" stroke-width="15" stroke-linejoin="miter"/>
    {engraving}
  </mask>
  <path d="{DOME}{GUARD}" fill="{body}" mask="url(#{prefix}-cut)"/>
  <path class="eye" d="{EYE}" fill="{eye}"/>
  <path class="bolt" d="{BOLT}" fill="{bolt}"/>"""


# --- The wordmark ---------------------------------------------------------
# Angular strokes on a 60 x 80 cell, closer to carved runes than to a typeface.
GLYPHS: dict[str, tuple[int, list[str]]] = {
    "R": (54, ["M6 80V6H38L48 16V34L38 44H6", "M26 44L50 80"]),
    "U": (56, ["M6 0V64L16 74H40L50 64V0"]),
    "S": (54, ["M48 6H16L6 16V30L16 40H38L48 50V64L38 74H4"]),
    "T": (56, ["M0 6H56", "M28 6V80"]),
    "O": (60, ["M30 6L54 26V54L30 74L6 54V26Z"]),
    "D": (56, ["M6 6H32L50 24V56L32 74H6Z"]),
    "I": (12, ["M6 0V80"]),
    "N": (56, ["M6 80V5L50 75V0"]),
}
GAP = 18


def shift(path: str, dx: float) -> str:
    """Moves an absolute M/L/H/V/Z path sideways, so a gradient can span letters."""
    out = []
    for command, numbers in re.findall(r"([MLHVZ])([^MLHVZ]*)", path):
        values = [float(n) for n in numbers.split()]
        if command in "ML":
            values = [v + dx if i % 2 == 0 else v for i, v in enumerate(values)]
        elif command == "H":
            values = [v + dx for v in values]
        out.append(command + " ".join(f"{v:g}" for v in values))
    return "".join(out)


def wordmark(first: str, second: str, width: float = 12) -> tuple[str, float]:
    x = 0.0
    out = []
    for index, letter in enumerate("RUSTODIN"):
        advance, strokes = GLYPHS[letter]
        paint = first if index < 4 else second
        paths = "".join(f'<path d="{shift(d, x)}"/>' for d in strokes)
        out.append(f'<g stroke="{paint}">{paths}</g>')
        x += advance + GAP
    group = (
        f'<g fill="none" stroke-width="{width:g}" stroke-linejoin="miter" '
        f'stroke-miterlimit="3">{"".join(out)}</g>'
    )
    return group, x - GAP


# A small stroke alphabet for taglines and labels, on a 10 x 14 grid.
SMALL: dict[str, tuple[int, str]] = {
    "A": (10, "M0 14V5L5 0L10 5V14M0 9H10"), "B": (10, "M0 0H7L9 2V5L7 7H0M7 7L10 9V12L8 14H0V0"),
    "C": (10, "M10 2L8 0H2L0 2V12L2 14H8L10 12"), "D": (10, "M0 0H7L10 3V11L7 14H0Z"),
    "E": (9, "M9 0H0V14H9M0 7H7"), "F": (9, "M9 0H0V14M0 7H7"),
    "G": (10, "M10 2L8 0H2L0 2V12L2 14H8L10 12V7H6"), "H": (10, "M0 0V14M10 0V14M0 7H10"),
    "I": (0, "M0 0V14"), "J": (8, "M8 0V12L6 14H2L0 12"), "K": (10, "M0 0V14M10 0L1 7L10 14"),
    "L": (8, "M0 0V14H8"), "M": (12, "M0 14V0L6 7L12 0V14"), "N": (10, "M0 14V0L10 14V0"),
    "O": (10, "M2 0H8L10 2V12L8 14H2L0 12V2Z"), "P": (10, "M0 14V0H8L10 2V6L8 8H0"),
    "Q": (10, "M2 0H8L10 2V12L8 14H2L0 12V2ZM6 10L10 14"), "R": (10, "M0 14V0H8L10 2V6L8 8H0M5 8L10 14"),
    "S": (10, "M10 2L8 0H2L0 2V5L2 7H8L10 9V12L8 14H2L0 12"), "T": (10, "M0 0H10M5 0V14"),
    "U": (10, "M0 0V12L2 14H8L10 12V0"), "V": (10, "M0 0L5 14L10 0"),
    "W": (14, "M0 0L3 14L7 4L11 14L14 0"), "X": (10, "M0 0L10 14M10 0L0 14"),
    "Y": (10, "M0 0L5 7L10 0M5 7V14"), "Z": (10, "M0 0H10L0 14H10"),
    "0": (10, "M2 0H8L10 2V12L8 14H2L0 12V2Z"), "1": (4, "M0 3L4 0V14"),
    "2": (10, "M0 2L2 0H8L10 2V5L0 14H10"), "3": (10, "M0 0H10L5 6H8L10 8V12L8 14H2L0 12"),
    "4": (10, "M8 14V0L0 9H10"), "6": (10, "M9 0H3L0 4V12L2 14H8L10 12V8L8 6H0"),
    "8": (10, "M2 0H8L10 2V5L8 7H2L0 9V12L2 14H8L10 12V9L8 7H2L0 5V2Z"),
    ".": (0, "M0 13V14"), "-": (6, "M0 7H6"), "/": (7, "M0 14L7 0"), "+": (8, "M0 7H8M4 3V11"),
    " ": (5, ""),
}


def small_text(text: str, x: float, y: float, scale: float, paint: str, weight: float = 1.7,
               tracking: float = 5, anchor: str = "start") -> str:
    parts, cursor = [], 0.0
    for char in text.upper():
        advance, path = SMALL[char]
        if path:
            parts.append(f'<path d="{path}" transform="translate({cursor:g} 0)"/>')
        cursor += advance + tracking
    total = (cursor - tracking) * scale
    if anchor == "middle":
        x -= total / 2
    elif anchor == "end":
        x -= total
    return (
        f'<g transform="translate({x:g} {y:g}) scale({scale:g})" fill="none" stroke="{paint}" '
        f'stroke-width="{weight:g}" stroke-linecap="square" stroke-linejoin="miter">{"".join(parts)}</g>'
    )


def small_width(text: str, scale: float, tracking: float = 5) -> float:
    return (sum(SMALL[c][0] + tracking for c in text.upper()) - tracking) * scale


def svg(width: float, height: float, title: str, desc: str, body: str) -> str:
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width:g} {height:g}" '
        f'width="{width:g}" height="{height:g}" role="img" aria-labelledby="t d">\n'
        f'  <title id="t">{title}</title>\n  <desc id="d">{desc}</desc>\n  {body}\n</svg>\n'
    )


def body_gradient(name: str, start: str, end: str) -> str:
    return (
        f'<linearGradient id="{name}" gradientUnits="userSpaceOnUse" x1="42" y1="10" x2="214" y2="246">'
        f'<stop stop-color="{start}"/><stop offset="1" stop-color="{end}"/></linearGradient>'
    )


MARK_DESC = ("A front-facing Norse helm. One eye glows; a lightning bolt replaces the other, "
             "and circuit traces run across the dome.")


def logo(kind: str) -> str:
    paints = {
        "default": (VIOLET, "#6D3FE0", SKY, RUST),
        "dark": (ICE, "#C4B5FD", SKY, RUST),
        "light": ("#1B2230", INK, "#0284C7", RUST),
    }[kind]
    start, end, eye, bolt = paints
    return svg(256, 256, "Rustodin", MARK_DESC,
               f"<defs>{body_gradient('g', start, end)}</defs>\n  {helm('m', 'url(#g)', eye, bolt)}")


def icon() -> str:
    """App icon: the mark on a tile, without the traces that blur at 16 px."""
    mark = helm("i", "url(#g)", SKY, RUST, traces=False)
    return svg(256, 256, "Rustodin app icon", MARK_DESC, f"""<defs>
    <linearGradient id="tile" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#1A2130"/><stop offset="1" stop-color="{INK}"/></linearGradient>
    {body_gradient('g', '#A78BFA', '#7C3AED')}
  </defs>
  <rect x="4" y="4" width="248" height="248" rx="54" fill="url(#tile)" stroke="{VIOLET}" stroke-opacity=".45" stroke-width="3"/>
  <g transform="translate(24.500 22) scale(.81)">{mark}</g>""")


def gear(cx: float, cy: float, outer: float, inner: float, teeth: int) -> str:
    """A cog outline: the Rust half of the name, kept in the background."""
    import math

    points = []
    step = 2 * math.pi / teeth
    for i in range(teeth):
        for fraction, radius in ((-0.30, inner), (-0.20, outer), (0.20, outer), (0.30, inner)):
            angle = (i + fraction) * step - math.pi / 2
            points.append(f"{cx + radius * math.cos(angle):.1f} {cy + radius * math.sin(angle):.1f}")
    return "M" + "L".join(points) + "Z"


MOTION = """<style>
    .pulse{stroke-dasharray:46 1400;stroke-dashoffset:46;animation:run 7s linear infinite}
    .b{animation-delay:-2.4s;animation-duration:9s}.c{animation-delay:-5s;animation-duration:8s}
    .halo{animation:breathe 5s ease-in-out infinite}
    @keyframes run{to{stroke-dashoffset:-1400}}
    @keyframes breathe{50%{opacity:.45}}
    @media (prefers-reduced-motion:reduce){.pulse,.halo{animation:none}}
  </style>"""

RUNS = (
    ("a", "M0 92H70L104 126H196", SKY),
    ("b", "M0 300H92L128 264H196", VIOLET),
    ("c", "M404 300H520L548 328H1060L1090 298H1280", SKY),
    ("b", "M404 108H470L498 80H1010L1040 50H1280", VIOLET),
    ("c", "M0 196H176", RUST),
)
BANNER_PADS = ((196, 126), (196, 264), (404, 300), (404, 108), (176, 196), (1060, 328), (1010, 80))


def banner(dark: bool) -> str:
    if dark:
        back, edge, ink, line, line_opacity = INK, "#161B27", ICE, "#3B4657", "1"
        body = ("#A78BFA", "#6D3FE0")
        second, tag, eye = "url(#w)", GREY, SKY
        glow = (".34", ".20")
    else:
        back, edge, ink, line, line_opacity = "#FFFFFF", ICE, INK, "#C9D4E0", "1"
        body = (VIOLET, "#5B2FD0")
        second, tag, eye = "url(#w)", "#57606A", "#0EA5E9"
        glow = (".16", ".12")
    word, width = wordmark(ink, second, 12)
    scale = 1.32
    left = 486
    traces = "".join(f'<path d="{d}"/>' for _, d, _ in RUNS)
    pulses = "".join(
        f'<path class="pulse {name}" d="{d}" stroke="{paint}"/>' for name, d, paint in RUNS
    )
    pads = "".join(f'<circle cx="{x}" cy="{y}" r="4.500"/>' for x, y in BANNER_PADS)
    tagline = "FLASH SMARTER. STAY IN CONTROL."
    return svg(1280, 400, "Rustodin. Flash smarter. Stay in control.",
               "The Rustodin helm beside the Rustodin wordmark, on a circuit board background.", f"""{MOTION}
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1"><stop stop-color="{back}"/><stop offset="1" stop-color="{edge}"/></linearGradient>
    <radialGradient id="ga" gradientUnits="userSpaceOnUse" cx="300" cy="196" r="330"><stop stop-color="{VIOLET}" stop-opacity="{glow[0]}"/><stop offset="1" stop-color="{VIOLET}" stop-opacity="0"/></radialGradient>
    <radialGradient id="gb" gradientUnits="userSpaceOnUse" cx="1130" cy="330" r="420"><stop stop-color="{SKY}" stop-opacity="{glow[1]}"/><stop offset="1" stop-color="{SKY}" stop-opacity="0"/></radialGradient>
    <linearGradient id="w" gradientUnits="userSpaceOnUse" x1="290" y1="0" x2="530" y2="80"><stop stop-color="{VIOLET}"/><stop offset="1" stop-color="{eye}"/></linearGradient>
    <pattern id="grid" width="32" height="32" patternUnits="userSpaceOnUse"><path d="M32 0H0V32" fill="none" stroke="{line}" stroke-opacity=".28" stroke-width="1"/></pattern>
    <linearGradient id="fade" x1="0" y1="0" x2="1" y2="0"><stop stop-color="#fff" stop-opacity=".1"/><stop offset=".3" stop-color="#fff"/><stop offset="1" stop-color="#fff" stop-opacity=".12"/></linearGradient>
    <mask id="gm"><rect width="1280" height="400" fill="url(#fade)"/></mask>
    <clipPath id="card"><rect width="1280" height="400" rx="20"/></clipPath>
    {body_gradient('g', *body)}
  </defs>
  <g clip-path="url(#card)">
    <rect width="1280" height="400" fill="url(#bg)"/>
    <rect width="1280" height="400" fill="url(#grid)" mask="url(#gm)"/>
    <rect class="halo" width="1280" height="400" fill="url(#ga)"/>
    <rect width="1280" height="400" fill="url(#gb)"/>
    <g fill="none" stroke="{line}" stroke-opacity="{line_opacity}" stroke-width="2">{traces}</g>
    <g fill="none" stroke-width="2.500" stroke-linecap="round">{pulses}</g>
    <g fill="{back}" stroke="{line}" stroke-width="2">{pads}</g>
    <path d="{gear(300, 200, 164, 150, 24)}" fill="none" stroke="{RUST}" stroke-opacity=".55" stroke-width="2"/>
    <circle cx="300" cy="200" r="138" fill="{back}" fill-opacity=".55" stroke="{line}" stroke-width="1.500"/>
  </g>
  <g transform="translate(198 98) scale(.8)">{helm('b', 'url(#g)', eye, RUST)}</g>
  <g transform="translate({left} 134) scale({scale})">{word}</g>
  {small_text(tagline, left + 8, 276, 1.32, tag, 1.7, 6.8)}""")


def footer(dark: bool) -> str:
    line = "#3B4657" if dark else "#C9D4E0"
    ink = ICE if dark else INK
    eye = SKY if dark else "#0EA5E9"
    body = ("#A78BFA", "#6D3FE0") if dark else (VIOLET, "#5B2FD0")
    word, width = wordmark(ink, "url(#w)", 12)
    scale = .34
    left = 640 - width * scale / 2
    right = 640 + width * scale / 2
    return svg(1280, 170, "Rustodin", "The Rustodin helm and wordmark between two circuit traces.", f"""{MOTION}
  <defs>
    {body_gradient('g', *body)}
    <linearGradient id="w" gradientUnits="userSpaceOnUse" x1="290" y1="0" x2="530" y2="80"><stop stop-color="{VIOLET}"/><stop offset="1" stop-color="{eye}"/></linearGradient>
    <linearGradient id="l" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="560" y2="0"><stop stop-color="{line}" stop-opacity="0"/><stop offset="1" stop-color="{line}"/></linearGradient>
    <linearGradient id="r" gradientUnits="userSpaceOnUse" x1="720" y1="0" x2="1280" y2="0"><stop stop-color="{line}"/><stop offset="1" stop-color="{line}" stop-opacity="0"/></linearGradient>
  </defs>
  <g fill="none" stroke-width="2">
    <path d="M0 64H420L444 88H{left - 22:.1f}" stroke="url(#l)"/><path d="M0 112H380L404 88" stroke="url(#l)"/>
    <path d="M1280 64H860L836 88H{right + 22:.1f}" stroke="url(#r)"/><path d="M1280 112H900L876 88" stroke="url(#r)"/>
    <path class="pulse" d="M0 64H420L444 88H{left - 22:.1f}" stroke="{VIOLET}" stroke-linecap="round"/>
    <path class="pulse b" d="M1280 64H860L836 88H{right + 22:.1f}" stroke="{eye}" stroke-linecap="round"/>
  </g>
  <g fill="{RUST}"><circle cx="{left - 22:.1f}" cy="88" r="4"/><circle cx="{right + 22:.1f}" cy="88" r="4"/></g>
  <g transform="translate(601 8) scale(.305)">{helm('f', 'url(#g)', eye, RUST)}</g>
  <g transform="translate({left:.1f} 112) scale({scale})">{word}</g>""")


def divider() -> str:
    """One neutral divider that reads on both GitHub themes."""
    return svg(1280, 20, "Divider", "A thin circuit trace.", f"""<defs>
    <linearGradient id="a" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="600" y2="0"><stop stop-color="{VIOLET}" stop-opacity="0"/><stop offset="1" stop-color="{VIOLET}"/></linearGradient>
    <linearGradient id="z" gradientUnits="userSpaceOnUse" x1="680" y1="0" x2="1280" y2="0"><stop stop-color="{SKY}"/><stop offset="1" stop-color="{SKY}" stop-opacity="0"/></linearGradient>
  </defs>
  <g fill="none" stroke-width="1.500"><path d="M0 14H560L568 6H618" stroke="url(#a)"/><path d="M1280 14H720L712 6H662" stroke="url(#z)"/></g>
  <path d="M645 0L632 11H639.500L635 20L648 8H640.500L650 0Z" fill="{RUST}"/>""")


PLATFORM_ART = {
    "windows": '<path d="M20 18H33V31H20ZM36 18H49V31H36ZM20 34H33V47H20ZM36 34H49V47H36Z" fill="{p}"/>',
    "linux": '<path d="M19 18H51V47H19Z" fill="none" stroke="{p}" stroke-width="2.500"/><path d="M25 26L31 32L25 38M34 39H44" fill="none" stroke="{p}" stroke-width="2.500"/>',
    "macos": '<path d="M22 18H48V38H22ZM16 43H54" fill="none" stroke="{p}" stroke-width="2.500" stroke-linejoin="round"/><path d="M31 28H39" stroke="{p}" stroke-width="2.500"/>',
}


def platform_button(name: str, title: str, detail: str, paint: str) -> str:
    art = PLATFORM_ART[name].replace("{p}", paint)
    return svg(270, 66, f"{title}: {detail}", f"Jump to the {title} instructions.", f"""<rect x="1" y="1" width="268" height="64" rx="12" fill="{INK}" stroke="{paint}" stroke-opacity=".6" stroke-width="1.500"/>
  {art}
  {small_text(title, 72, 17, 1.05, ICE, 1.9)}
  {small_text(detail, 72, 41, .68, GREY, 1.8)}""")


def outputs() -> dict[str, str]:
    return {
        "logo.svg": logo("default"),
        "logo-dark.svg": logo("dark"),
        "logo-light.svg": logo("light"),
        "icon.svg": icon(),
        "banner.svg": banner(True),
        "banner-light.svg": banner(False),
        "footer.svg": footer(True),
        "footer-light.svg": footer(False),
        "dividers/circuit.svg": divider(),
        "badges/windows.svg": platform_button("windows", "WINDOWS", "X86-64 + ARM64", SKY),
        "badges/linux.svg": platform_button("linux", "LINUX", "X86-64 + ARM64", RUST),
        "badges/macos.svg": platform_button("macos", "MACOS", "INTEL + APPLE SILICON", VIOLET),
    }


def raster() -> None:
    """App icons for window, installer and bundle use."""
    import io
    import subprocess

    from PIL import Image

    target = ASSETS / "icons"
    target.mkdir(parents=True, exist_ok=True)

    def render(size: int) -> "Image.Image":
        data = subprocess.run(
            ["rsvg-convert", "-w", str(size), "-h", str(size), str(ASSETS / "icon.svg")],
            check=True, capture_output=True,
        ).stdout
        return Image.open(io.BytesIO(data)).convert("RGBA")

    for size in (32, 64, 128, 256, 512):
        render(size).save(target / f"rustodin-{size}.png", optimize=True)
    sizes = [(s, s) for s in (16, 24, 32, 48, 64, 128, 256)]
    render(256).save(target / "rustodin.ico", sizes=sizes,
                     append_images=[render(s) for s, _ in sizes[:-1]])
    render(1024).save(target / "rustodin.icns")


def main() -> int:
    check = "--check" in sys.argv[1:]
    stale = []
    for name, content in outputs().items():
        path = ASSETS / name
        if check:
            if not path.exists() or path.read_text(encoding="utf-8") != content:
                stale.append(name)
            continue
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")
    if stale:
        print("Out of date, run scripts/branding.py:", ", ".join(stale))
        return 1
    if "--raster" in sys.argv[1:]:
        raster()
    print("ok" if check else f"wrote {len(outputs())} files to {ASSETS}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
