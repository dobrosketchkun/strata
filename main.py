import math
import os
import argparse
from pathlib import Path
import time
import numpy as np
import pygame as pg
from solver import Solver, ti, W, H, DT
from world import World

import materials as mat

TOOLS = [
    "Water",
    "Sand",
    "Oil",
    "Fire",
    "Stone",
    "Timber",
    "Blast",
    "Erase",
    "Chisel",
    "Smoke",
    "Steam",
    "Fuel gas",
    "Lava",
    "Snow",
]
KEYS = "12345678CQWELN"
BRUSH = {
    0: mat.WATER,
    1: mat.SAND,
    2: mat.OIL,
    3: mat.FIRE,
    9: mat.SMOKE,
    10: mat.STEAM,
    11: mat.GAS,
    12: mat.LAVA,
    13: mat.SNOW,
}
COLORS = [
    mat.COLORS[BRUSH[i]]
    if i in BRUSH
    else {4: "#8493a9", 5: "#d28c56", 6: "#ffc799", 7: "#e6ecf6", 8: "#e4ba99"}[i]
    for i in range(len(TOOLS))
]
ORDER = [0, 1, 2, 3, 4, 5, 6, 13, 12, 11, 10, 9, 8, 7]
BUTTONS = {
    tool: pg.Rect(20 + (i % 7) * 138, 630 + (i // 7) * 41, 132, 36)
    for i, tool in enumerate(ORDER)
}
HINTS = [
    "Quenches flames and cools lava. Sustained heat makes steam.",
    "Shift the wind or raise cohesion to change how grains pile up.",
    "Hold fire against the surface. Ignited oil feeds flames for several seconds.",
    "Keep the flame near fuel. Timber needs sustained heat before it chars through.",
    "Build a ceiling to trap gas. Cut a vent and watch the plume escape.",
    "Build from stone or the floor. Exposed wood burns through in small patches.",
    "Break structures and scatter particles with a radial impulse.",
    "Remove matter cleanly without creating debris.",
    "Chip stone and split wood. Right-drag works with any tool.",
    "Drifts upward and lingers for 24 to 38 seconds. Try changing the wind.",
    "Collect it under a roof. After 9 to 15 seconds it condenses and falls as water.",
    "Rises and gathers under ceilings. Light the edge of a cloud to start a flame front.",
    "Melts snow, heats fuel and boils water. Quenching it creates rocky grains.",
    "Soft grains cling together. Fire or lava melts them into water.",
]
SCENES = ["Breakwater", "Dam release", "Hourglass", "Empty tank", "Firebox"]
PARAMS = [
    ("Gravity", 0, 200),
    ("Pressure", 0, 2400),
    ("Viscosity", 0, 70),
    ("Friction", 0, 2),
    ("Cohesion", 0, 180),
    ("Wind", -120, 120),
]
BG, PANEL, FG, MUTED, ACCENT = "#0d121b", "#161f2d", "#edf4ff", "#9dafc7", "#62ead2"
VIEW = pg.Rect(20, 76, 960, 540)
S = 3


TICK_SECONDS = 3 * DT


class PhysicsClock:
    """Accumulate real time in fixed physics ticks. Bound backlog after a stall."""

    def __init__(self):
        self.pending = 0.0

    def due(self, elapsed, paused=False, step=False):
        if paused or step:
            self.pending = 0.0
            return int(step)
        self.pending = min(12.0, self.pending + elapsed / TICK_SECONDS)
        count = min(4, int(self.pending + 1e-8))
        self.pending -= count
        return count


def label(text, x, y, color=FG, size=16):
    if size not in fonts:
        fonts[size] = pg.font.SysFont("segoeui", size, bold=size >= 18)
    screen.blit(fonts[size].render(str(text), True, color), (x, y))


def box(rect, color=PANEL):
    pg.draw.rect(screen, color, rect, border_radius=6)


def gas_layer(pixels, x, y, colors, kind):
    # Splat airborne density into a soft 3x3 footprint. Draw solids over it.
    mask = (kind >= mat.FIRE) & (kind <= mat.GAS)
    if not mask.any():
        return
    layer = np.zeros((W + 2, H + 2, 3), np.int16)
    rgb = colors[mask] - [19, 28, 42]
    rgb[kind[mask] == mat.FIRE] = [245, 83, 12]
    np.add.at(layer, (x[mask] + 1, y[mask] + 1), rgb)
    horiz = layer[:-2] + 2 * layer[1:-1] + layer[2:]
    light = (horiz[:, :-2] + 2 * horiz[:, 1:-1] + horiz[:, 2:]) // 11
    pixels[:] = np.minimum(255, pixels + light)


def render(w):
    screen.fill(BG)
    label("STRATA", 20, 15, ACCENT, 29)
    label("Matter sandbox    /    " + SCENES[scene - 1], 155, 24, FG, 18)
    stats = f"{ti.cfg.arch.name.upper()}     {len(w.p):,} particles     {len(w.moving)} bodies     {clock.get_fps():.0f} fps"
    label(stats, 556, 26, MUTED)
    pixels = backdrop.copy()
    if len(w.p):
        x, y = w.p[:, :2].astype(int).T
        colors = palette[w.p[:, 4].astype(int)]
        colors[w.p[:, 6] == 1] = [216, 148, 83]
        colors[w.p[:, 6] == 2] = [141, 158, 175]
        kind = w.p[:, 4]
        fire = (kind == mat.FIRE) | (kind == mat.BURNING)
        colors[fire, 1] = 95 + (w.p[fire, 5] * 260 % 139).astype(int)
        smoke = kind == mat.SMOKE
        fade = np.minimum(1.0, w.p[smoke, 5:6] / 5.0)
        colors[smoke] = [19, 28, 42] + fade * [104, 116, 130]
        oil = kind == mat.OIL
        colors[oil, 0] += np.minimum(65, w.p[oil, 7] * 210).astype(int)
        shade = ((np.arange(len(x)) * 17) % 29 - 14)[:, None]
        # Close single-pixel gaps in water without changing the physics.
        wet = np.zeros((W, H), bool)
        wet[x, y] = w.p[:, 4] == 0
        fill = (wet[2:, 1:-1] & wet[:-2, 1:-1]) | (wet[1:-1, 2:] & wet[1:-1, :-2])
        pixels[1:-1, 1:-1][fill] = [39, 129, 207]
        gas_layer(pixels, x, y, colors, kind)
        solid = (kind < mat.SMOKE) | (kind > mat.GAS)
        pixels[x[solid], y[solid]] = np.clip((colors + shade)[solid], 0, 255)
    for coords, rgb in w.colors:
        pixels[coords] = rgb
    if w.heat.any() and w.wood:
        # Highlight charred spots on stationary timber.
        coords, _ = w.colors[-1]
        intensity = w.heat[coords[0] // 4, coords[1] // 4].clip(0, 1)[:, None]
        pixels[coords] = pixels[coords] * (1 - intensity) + [245, 66, 23] * intensity
    pg.surfarray.blit_array(canvas, pixels)
    for body, piece in w.moving.items():
        if piece.surface is None:
            piece.surface = pg.surfarray.make_surface(piece.image).convert()
            piece.surface.set_colorkey((0, 0, 0))
        width, height = piece.surface.get_size()
        x, y = body.local_to_world(
            piece.corner - piece.origin + (width * 0.5, height * 0.5)
        )
        rotated = pg.transform.rotate(piece.surface, -math.degrees(body.angle))
        canvas.blit(
            rotated,
            (
                round(x - rotated.get_width() * 0.5),
                round(y - rotated.get_height() * 0.5),
            ),
        )
    pg.transform.scale(canvas, VIEW.size, screen.subsurface(VIEW))
    screen.set_clip(VIEW)
    if VIEW.collidepoint(mouse):
        pg.draw.circle(screen, COLORS[8 if drag == 8 else tool], mouse, radius * S, 1)
    if paused:
        box((32, 88, 95, 32))
        label("PAUSED", 46, 93, ACCENT)
    if w.overflow:
        label("Dense cell limit reached", 720, 88, COLORS[3])
    screen.set_clip(None)
    hover = next((i for i, r in BUTTONS.items() if r.collidepoint(mouse)), None)
    for i, r in BUTTONS.items():
        active = i == tool
        box(r, COLORS[i] if active else "#253447" if i == hover else PANEL)
        pg.draw.circle(screen, BG if active else COLORS[i], (r.x + 13, r.y + 18), 4)
        label(TOOLS[i], r.x + 25, r.y + 6, BG if active else FG, 17)
        label(KEYS[i], r.right - 23, r.y + 8, BG if active else MUTED, 14)
    focus = hover if hover is not None else tool
    label(TOOLS[focus], 20, 716, COLORS[focus], 18)
    label(HINTS[focus], 116, 717, FG, 16)
    label(
        "Left drag   Paint       Right drag   Chisel       Wheel   Brush size       Space   Pause       .   Step       R   Reset",
        20,
        748,
        MUTED,
    )
    box((1000, 76, 260, 695))
    label("Experiments", 1020, 93, FG, 21)
    for i, name in enumerate(SCENES):
        y = 132 + 37 * i
        box((1016, y, 228, 32), "#214344" if i + 1 == scene else "#202c3c")
        label(f"F{i + 1}", 1028, y + 5, ACCENT if i + 1 == scene else MUTED)
        label(name, 1070, y + 5)
    label("Physics", 1020, 331, FG, 21)
    for i, (name, lo, hi) in enumerate(PARAMS):
        y = 376 + 48 * i
        val = w.params[i]
        label(name, 1020, y)
        label(f"{val:.2f}" if i == 3 else f"{val:.0f}", 1192, y, ACCENT)
        px = 1022 + int(216 * (val - lo) / (hi - lo))
        pg.draw.line(screen, "#38495c", (1022, y + 32), (1238, y + 32), 4)
        pg.draw.line(screen, ACCENT, (1022, y + 32), (px, y + 32), 4)
        pg.draw.circle(screen, FG, (px, y + 32), 6)
    label(f"Brush radius    {radius} px", 1020, 674, MUTED)
    for x, title in [(1016, "Play" if paused else "Pause"), (1134, "Reset")]:
        box((x, 714, 110, 40), "#29394b")
        label(title, x + 29, 721, FG, 18)
    pg.display.flip()


def paint(w, x, y, kind):
    if kind in (6, 7, 8):
        w.cut((x, y), radius, kind == 6, chisel=kind == 8)
    elif kind in (4, 5):
        for a in range(max(0, (x - radius)), min(W, (x + radius) + 1)):
            for b in range(max(0, (y - radius)), min(H, (y + radius) + 1)):
                if (a + 0.5 - x) ** 2 + (b + 0.5 - y) ** 2 <= radius**2:
                    w.rock.discard((a, b))
                    w.wood.discard((a, b))
                    (w.rock if kind == 4 else w.wood).add((a, b))
        w.rebuild(release=kind != 5)
    else:
        grid = np.mgrid[-radius:radius:1.1, -radius:radius:1.1].reshape(2, -1).T
        points = np.round(grid[(grid**2).sum(1) < radius**2] + [x, y]).astype(int)
        occupied = np.zeros((W, H), bool)
        existing = w.p
        if kind == 3:
            # Allow a flame to contact a full oil surface or a dense gas cloud.
            existing = w.p[w.p[:, 4] == mat.FIRE]
        occupied[tuple(np.rint(existing[:, :2]).astype(int).T)] = True
        valid = ((points > 0) & (points < [W, H])).all(1)
        points = points[valid]
        points = points[~occupied[tuple(points.T)]]
        w.add([p for p in points if tuple(p) not in w.statics], BRUSH[kind])


def init(cpu):
    ti.init(
        arch=ti.cpu if cpu else ti.cuda,
        offline_cache_file_path=str(Path(__file__).resolve().parent / ".cache"),
    )
    return Solver()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--paused", action="store_true")
    parser.add_argument("--cpu", action="store_true")
    parser.add_argument("--scene", type=int, choices=range(1, 6), default=1)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--test", action="store_true")
    mode.add_argument(
        "--stress",
        type=int,
        choices=(20, 60),
        help="Run the bridge collapse at this display FPS cap",
    )
    args = parser.parse_args()
    if args.test or args.stress:
        os.environ["SDL_VIDEODRIVER"] = "dummy"
    solver = init(args.cpu)
    pg.display.init()
    pg.font.init()
    pg.display.set_caption("Strata   /   Matter sandbox")
    screen = pg.display.set_mode((1280, 790))
    fonts = {}
    canvas = pg.Surface((W, H))
    backdrop = np.full((W, H, 3), [19, 28, 42], np.uint8)
    backdrop[::10, ::10] = [45, 60, 79]
    palette = np.array([pg.Color(c)[:3] for c in mat.COLORS])
    clock = pg.time.Clock()
    scene = args.scene
    w = World(solver, scene)
    paused, running = args.paused and not (args.test or args.stress), True
    tool, radius, slider, drag = 6, 9, None, None
    physics = PhysicsClock()
    if args.stress:
        w = World(solver, 1)
        scene = 1
        w.tick()  # exclude CUDA compilation
        blasts = {
            12: (50, 100),
            22: (270, 100),
            42: (160, 70),
            55: (32, 150),
            65: (230, 100),
        }
        samples = []
    start = last = time.perf_counter()
    frames = 0
    while running:
        was_paused = paused
        mouse = pg.mouse.get_pos()
        step = False
        reset = False
        for e in pg.event.get():
            if e.type == pg.QUIT:
                running = False
            if e.type == pg.KEYDOWN:
                if e.key == pg.K_ESCAPE:
                    running = False
                elif e.key == pg.K_SPACE:
                    paused = not paused
                elif e.key == pg.K_PERIOD:
                    paused = step = True
                elif e.key == pg.K_r:
                    reset = True
                elif pg.key.name(e.key).upper() in list(KEYS):
                    tool = KEYS.index(pg.key.name(e.key).upper())
                elif pg.K_F1 <= e.key <= pg.K_F5:
                    scene = e.key - pg.K_F1 + 1
                    reset = True
            if e.type == pg.MOUSEWHEEL:
                radius = max(3, min(26, radius + e.y))
            if e.type == pg.MOUSEBUTTONUP:
                if drag == 5:
                    w.rebuild()
                slider = drag = None
            if e.type == pg.MOUSEBUTTONDOWN and e.button in (1, 3):
                x, y = e.pos
                if VIEW.collidepoint(e.pos):
                    drag = 8 if e.button == 3 else tool
                    last_paint = ((x - 20) // S, (y - 76) // S)
                    paint(w, *last_paint, drag)
                    if drag == 6:
                        drag = None
                elif 630 <= y < 707 and x < 980:
                    tool = next(
                        (i for i, r in BUTTONS.items() if r.collidepoint(e.pos)), tool
                    )
                elif 1016 <= x <= 1244:
                    if 132 <= y < 317:
                        scene = (y - 132) // 37 + 1
                        reset = True
                    elif 376 <= y < 664:
                        slider = (y - 376) // 48
                    elif 714 <= y <= 754:
                        if x < 1134:
                            paused = not paused
                        else:
                            reset = True
        if reset:
            w = World(solver, scene)
            drag = slider = None
        if slider is not None:
            _, lo, hi = PARAMS[slider]
            w.params[slider] = lo + max(0, min(1, (mouse[0] - 1022) / 216)) * (hi - lo)
        if drag is not None and VIEW.collidepoint(mouse):
            pos = ((mouse[0] - 20) // S, (mouse[1] - 76) // S)
            if drag in BRUSH or pos != last_paint:
                paint(w, *pos, drag)
                last_paint = pos
        now = time.perf_counter()
        elapsed = now - last
        last = now
        if frames == 0 or reset:
            physics = PhysicsClock()
            elapsed = TICK_SECONDS
        elif was_paused:
            elapsed = 0
        ticks = 1 if args.test else physics.due(elapsed, paused, step)
        for _ in range(ticks):
            if args.stress and w.frame in blasts:
                w.cut(blasts[w.frame], 9, blast=True)
            w.tick()
        if frames == 0 and not args.stress:
            last = time.perf_counter()  # exclude first-use kernel compilation
        render(w)
        frames += 1
        if args.stress:
            clock.tick(args.stress)
            end = time.perf_counter()
            samples.append(end - now)
            if end - start >= 6:
                duration = end - start
                print(
                    f"{frames / duration:.1f} FPS, {duration:.2f}s elapsed, {(w.frame - 1) * TICK_SECONDS:.2f}s simulated, {len(w.moving)} bodies, p95 frame {np.percentile(samples, 95) * 1000:.1f}ms"
                )
                running = False
        elif args.test:
            if frames == 10:
                start = time.perf_counter()
            if frames == 100:
                print("Rendered frames/s", 90 / (time.perf_counter() - start))
                pg.image.save(screen, "preview.png")
                running = False
            clock.tick()
        else:
            clock.tick(60)
    pg.quit()
