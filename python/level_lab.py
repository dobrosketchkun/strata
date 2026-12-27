"""Standalone level streaming experiment. Run with --check for headless tests."""

import argparse
import time
import numpy as np
import pygame as pg

from main import PhysicsClock, init
from materials import SAND
from solids import mesh
from solver import W, H, LIMIT

CW, CH = 80, 60
NX, NY = W // CW, H // CH
assert (NX, NY) == (4, 3)
PARAMS = (96.0, 850.0, 10.0, 0.85, 0.0, 0.0)


def empty():
    return np.empty((0, 8), np.float32)


def generate(key):
    """Seeded terrain. Coordinates and stored particle positions are chunk-local."""
    x, y = key
    rng = np.random.default_rng([x % 2**32, y % 2**32, 37])
    floor = 46 + (y * 7) % 6
    cells = np.zeros((CW, CH), bool)
    cells[:, floor : floor + 5] = True
    if (x + 2 * y) % 3 == 0:
        cells[56:69, floor : floor + 5] = False
    if (x - y) % 3 == 0:
        cells[18:23, floor - 15 : floor] = True
    p = empty()
    if (x + y) % 2 == 0:
        points = np.mgrid[26:53:1.08, 16:35:1.08].reshape(2, -1).T
        p = np.zeros((len(points), 8), np.float32)
        p[:, :2] = points + rng.uniform(-0.02, 0.02, points.shape)
        if (x - y) % 4:
            p[:, 4] = SAND
            p[:, 5] = rng.uniform(0, 0.06, len(p))
    return cells, p


class Level:
    def __init__(self, solver, source=generate, cell_dtype=bool, anchor=(0, 0)):
        self.solver = solver
        self.source = source
        self.active = set()
        self.saved = {}
        self.origin = (0, 0)
        self.p = empty()
        self.width, self.height = solver.width, solver.height
        assert self.width % CW == self.height % CH == 0
        self.cells = np.zeros((self.width, self.height), cell_dtype)
        self.overflow = False
        self.shift(anchor)

    def shift(self, anchor):
        """Move only at tick boundaries. A page has exactly one owner."""
        ax, ay = anchor
        origin = (ax * CW, ay * CH)
        if self.active and origin == self.origin:
            return True
        keys = {
            (ax + i, ay + j)
            for i in range(self.width // CW)
            for j in range(self.height // CH)
        }
        incoming = {
            k: self.saved[k] if k in self.saved else self.source(k)
            for k in sorted(keys - self.active)
        }
        outgoing = {}
        keep = np.ones(len(self.p), bool)
        for k in self.active - keys:
            x, y = k[0] * CW - self.origin[0], k[1] * CH - self.origin[1]
            mask = (
                (self.p[:, 0] >= x)
                & (self.p[:, 0] < x + CW)
                & (self.p[:, 1] >= y)
                & (self.p[:, 1] < y + CH)
            )
            local = self.p[mask]
            local[:, :2] -= (x, y)
            outgoing[k] = (self.cells[x : x + CW, y : y + CH].copy(), local)
            keep[mask] = False
        if keep.sum() + sum(len(p) for _, p in incoming.values()) > LIMIT:
            return False  # Atomic refusal. Nothing in the old window has changed.
        dx, dy = self.origin[0] - origin[0], self.origin[1] - origin[1]
        retained = self.p[keep]
        if len(retained):
            retained[:, :2] += (dx, dy)
        arrays = [retained]
        cells = np.roll(self.cells, (dx, dy), axis=(0, 1))
        for k, (terrain, particles) in incoming.items():
            x, y = (k[0] - ax) * CW, (k[1] - ay) * CH
            cells[x : x + CW, y : y + CH] = terrain
            local = particles.copy()
            local[:, :2] += (x, y)
            arrays.append(local)
        self.saved.update(outgoing)
        for k in incoming:
            self.saved.pop(k, None)
        self.p = np.concatenate(arrays)
        # A float32 translation can round the last subpixel up to W or H.
        self.p[:, :2] = np.clip(
            self.p[:, :2], 0, [self.width - 0.0001, self.height - 0.0001]
        )
        self.cells, self.origin, self.active = cells, origin, keys
        self.remesh()
        return True

    def remesh(self):
        rows = [
            (x + w / 2, y + h / 2, 0, 0, 1, 0, w / 2, h / 2)
            for x, y, w, h in mesh(set(map(tuple, np.argwhere(self.cells).tolist())))
        ]
        self.boxes = np.array(rows or [(-50, -50, 0, 0, 1, 0, 1, 1)], np.float32)
        self.impulses = np.zeros((len(self.boxes), 2), np.float32)

    def tick(self, params=PARAMS):
        if len(self.p):
            self.impulses.fill(0)
            self.solver.advance(self.p, self.boxes, self.impulses, *params)
            self.overflow = bool(self.solver.overflow[None])

    def brush(self, x, y, mode):
        i, j = np.mgrid[x - 5 : x + 6, y - 5 : y + 6]
        mask = (i - x) ** 2 + (j - y) ** 2 <= 25
        i, j = i[mask], j[mask]
        if mode == "Dig":
            if self.cells[i, j].any():
                self.cells[i, j] = False
                self.remesh()
            return
        free = ~self.cells
        free[tuple(self.p[:, :2].astype(int).T)] = False
        points = np.column_stack((i, j))[free[i, j]][: LIMIT - len(self.p)]
        if len(points):
            p = np.zeros((len(points), 8), np.float32)
            p[:, :2] = points + 0.5
            if mode == "Sand":
                p[:, 4] = SAND
                p[:, 5] = np.arange(len(p)) % 7 * 0.01
            self.p = np.concatenate((self.p, p))


def check(solver):
    level = Level(solver, lambda key: (np.zeros((CW, CH), bool), empty()))
    # Compare a moving window with the same two particles in a fixed window.
    ref = Level(solver, level.source)
    for sim in (level, ref):
        sim.p = np.zeros((2, 8), np.float32)
        sim.p[:, :2] = [(159.4, 119.4), (160.6, 120.6)]
        sim.p[:, 2:4] = [20, 20]
        sim.p[0, 2:4] = [24, 24]
    params = (0.0, *PARAMS[1:])
    level.tick(params)
    ref.tick(params)
    assert level.p[0, 2] < 24 and level.p[1, 2] > 20  # viscosity across both seams
    assert level.shift((1, 1))
    for _ in range(18):
        level.tick(params)
        ref.tick(params)
    actual = level.p.copy()
    actual[:, :2] += level.origin
    assert (actual[:, :2] > [160, 120]).all()
    np.testing.assert_allclose(actual, ref.p, atol=0.002)
    print(
        "Cross-seam interaction and motion passed. Max error", abs(actual - ref.p).max()
    )
    level.cells[81:84, 65:68] = True
    level.remesh()
    before = level.p.copy()
    terrain = level.cells.copy()
    for anchor in [(-8, 5), (9, -4), (0, 0), (1, 1)]:
        assert level.shift(anchor)
        assert not level.active.intersection(level.saved)
        assert len(level.p) + sum(len(p) for _, p in level.saved.values()) == 2
    np.testing.assert_allclose(level.p, before, atol=0.0001)
    assert np.array_equal(level.cells, terrain)
    print("Unload, return and terrain edit retention passed")
    level.cells[60:110, 90:95] = True
    level.remesh()
    level.p = np.zeros((2, 8), np.float32)
    level.p[:, :2] = [(79, 80), (81, 80)]
    level.p[:, 4] = SAND
    level.shift((9, 9))
    level.shift((1, 1))
    for _ in range(60):
        level.tick()
    assert np.allclose(level.p[:, 1], 89.49, atol=0.01), level.p
    level.brush(80, 92, "Dig")
    for _ in range(60):
        level.tick()
    assert (level.p[:, 1] > 110).all()
    print("Restored floor collision and digging across a seam passed")
    level = Level(solver)
    start = time.perf_counter()
    for step in range(120):
        if step % 10 == 0:
            assert level.shift((step // 10, step // 30))
        level.tick()
        assert not level.overflow and np.isfinite(level.p).all()
        assert (level.p[:, :2] >= 0).all() and (level.p[:, :2] < [W, H]).all()
    print(
        "Scrolling test:",
        len(level.active),
        "active,",
        len(level.saved),
        "stored,",
        round(120 / (time.perf_counter() - start)),
        "ticks/s",
    )


def play(solver, smoke_test=False):
    if smoke_test:
        import os

        os.environ["SDL_VIDEODRIVER"] = "dummy"
    pg.display.init()
    pg.font.init()
    screen = pg.display.set_mode((1040, 720))
    pg.display.set_caption("Strata   /   Level lab")
    font = pg.font.SysFont("segoeui", 17)
    bold = pg.font.SysFont("segoeui", 20, bold=True)
    view = pg.Rect(40, 68, 960, 540)
    canvas = pg.Surface((160, 90))
    level = Level(solver)
    clock = pg.time.Clock()
    timer = PhysicsClock()
    center = np.array([160, 90])
    offset = np.array([80, 45])
    mode = "Pan"
    buttons = {
        name: pg.Rect(40 + i * 128, 626, 116, 39)
        for i, name in enumerate(
            ["Pan", "Dig", "Water", "Sand", "Grid", "Home", "Pause"]
        )
    }
    grid = True
    paused = False
    dragging = False
    blocked = False
    last = time.perf_counter()

    def text(msg, x, y, color="#c7d6e5", title=False):
        screen.blit((bold if title else font).render(msg, True, color), (x, y))

    frame = 0
    while True:
        now = time.perf_counter()
        elapsed = now - last
        last = now
        target = center.copy()
        for e in pg.event.get():
            if e.type == pg.QUIT:
                pg.quit()
                return
            if e.type == pg.MOUSEBUTTONDOWN and e.button in (1, 3):
                if view.collidepoint(e.pos):
                    dragging = True
                    pan = e.button == 3 or mode == "Pan"
                    start = np.array(e.pos)
                    initial = center.copy()
                    if not pan:
                        local = (
                            center - level.origin - offset + (start - view.topleft) // 6
                        )
                        level.brush(*local, mode)
                for name, rect in buttons.items():
                    if rect.collidepoint(e.pos):
                        if name == "Grid":
                            grid = not grid
                        elif name == "Pause":
                            paused = not paused
                        elif name == "Home":
                            target[:] = [160, 90]
                        else:
                            mode = name
            if e.type == pg.MOUSEMOTION and dragging and pan:
                target = initial + (start - e.pos) // 6
            if e.type == pg.MOUSEBUTTONUP:
                dragging = False
        if smoke_test:
            target += np.array([8, 3])
        anchor = ((int(target[0]) - 40) // CW - 1, int(target[1]) // CH - 1)
        blocked = not level.shift(anchor)
        if not blocked:
            center = target
        left, top = center - level.origin - offset
        mouse = pg.mouse.get_pos()
        if dragging and not pan and view.collidepoint(mouse):
            level.brush(
                left + (mouse[0] - view.x) // 6, top + (mouse[1] - view.y) // 6, mode
            )
        for _ in range(timer.due(elapsed, paused)):
            level.tick()
        rgb = np.full((W, H, 3), [18, 28, 42], np.uint8)
        rgb[level.cells] = [91, 111, 132]
        rgb[level.cells & ~np.roll(level.cells, 1, axis=1)] = [136, 158, 175]
        if len(level.p):
            x, y = level.p[:, :2].astype(int).T
            rgb[x, y] = np.where(
                level.p[:, 4:5] == SAND, [242, 185, 83], [63, 174, 241]
            )
        screen.fill("#0d121b")
        text("STRATA   /   Level lab", 40, 20, "#62ead2", True)
        text(
            f"{len(level.active)} active     {len(level.saved)} stored     {len(level.p):,} particles     {clock.get_fps():.0f} fps",
            540,
            23,
        )
        pg.surfarray.blit_array(canvas, rgb[left : left + 160, top : top + 90])
        pg.transform.scale(canvas, view.size, screen.subsurface(view))
        if grid:
            for x in range((-left) % CW, 160, CW):
                pg.draw.line(screen, "#376561", (40 + x * 6, 68), (40 + x * 6, 607))
            for y in range((-top) % CH, 90, CH):
                pg.draw.line(screen, "#376561", (40, 68 + y * 6), (999, 68 + y * 6))
        for name, rect in buttons.items():
            active = name == mode or (name == "Grid" and grid)
            pg.draw.rect(
                screen, "#214344" if active else "#202c3c", rect, border_radius=6
            )
            text(
                "Play" if paused and name == "Pause" else name,
                rect.x + 25,
                rect.y + 7,
                "#62ead2" if active else "#edf4ff",
            )
        msg = "Drag to pan. Right-drag works with any brush. Home returns to the start."
        if blocked or level.overflow:
            msg = "Capacity reached. Active particles or neighbor cells are full."
        text(msg, 40, 678)
        text(f"{center[0]}, {center[1]}", 845, 678)
        pg.display.flip()
        clock.tick(60)
        frame += 1
        if smoke_test and frame == 30:
            pg.image.save(screen, ".cache/level.png")
            pg.quit()
            return


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--smoke-test", action="store_true")
    args = parser.parse_args()
    solver = init(False)
    if args.check:
        check(solver)
    else:
        play(solver, args.smoke_test)
