"""Pixel rendering for the mine. Static surfaces are shaded once per edit."""

import math
import pygame as pg
import numpy as np
from mine import VIEW, V, ROCK, WOOD, LAMP, ORE, random_for
from materials import COLORS, WATER, FIRE, BURNING, SAND

NAMES = (
    "Air",
    "Stone",
    "Timber",
    "Ore",
    "Lamp",
    "Splinters",
    "Rubble",
    "Miner",
    "Water",
    "Sand",
    "Oil",
    "Fire",
    "Smoke",
    "Steam",
    "Gas",
    "Lava",
    "Snow",
    "Burning oil",
    "Raw ore",
    "Gold",
    "Spores",
    "Frost",
    "Float",
    "Powder",
    "Elixir",
    "Gel",
    "Etch",
)

PALETTE = np.array([pg.Color(c)[:3] for c in COLORS])
PALETTE[WATER] = [25, 137, 179]


def backdrop(seed):
    rng = random_for(seed, 43, 12)
    s = pg.Surface((640, 360))
    x, y = np.mgrid[:640, :360]
    light = 0.55 + 0.25 * np.sin(x * 0.05) + 0.2 * np.sin(x * 0.032 + y * 0.04)
    for i in range(6):
        light += 0.35 * np.exp(-((((x + i * 19) % 112 - 56 - y * 0.25 % 18) / 12) ** 2))
    pg.surfarray.blit_array(
        s, (np.array([8, 17, 31]) + light[:, :, None] * [12, 48, 54]).astype(np.uint8)
    )
    # Silhouettes at different depths, with abandoned hoists and service decks.
    for layer, color in enumerate([(20, 47, 61), (16, 36, 49), (13, 28, 41)]):
        for i in range(0, 640, 87 + layer * 40):
            w = rng.integers(8, 26)
            pts = [
                (i + int(4 * math.sin(j * 0.06)) + rng.integers(-3, 4), j)
                for j in range(-8, 375, 7)
            ]
            pg.draw.polygon(
                s,
                color,
                pts + [(a + w + rng.integers(-4, 5), b) for a, b in reversed(pts)],
            )
    for j in range(0, 360, 65):
        c = (12, 25, 36)
        for i in range(-10, 640, 113):
            y = j + int(rng.integers(0, 39))
            pg.draw.rect(s, c, (i, y, 83, 3))
            for k in (i + 4, i + 54):
                pg.draw.rect(s, c, (k, y - 28, 3, 76))
                pg.draw.line(s, c, (k, y + 23), (k + 26, y), 2)
                pg.draw.line(s, c, (k + 26, y + 23), (k, y))
            pg.draw.lines(
                s,
                c,
                False,
                [(i + 5, y - 24), (i + 23, y - 18), (i + 38, y - 17), (i + 55, y - 24)],
            )
            pg.draw.circle(s, c, (i + 56, y - 19), 8, 2)
            for t in range(0, 360, 45):
                d = pg.Vector2(7, 0).rotate(t)
                pg.draw.line(s, c, (i + 56, y - 19), (i + 56 + d.x, y - 19 + d.y))
            pg.draw.rect(s, (163, 102, 56), (i + 24, y - 16, 1, 2))
    return s


def shade(level):
    cells = level.cells
    x, y = np.indices(cells.shape)
    x += level.origin[0]
    y += level.origin[1]
    rgb = np.zeros((*cells.shape, 3), np.int16)
    solid = cells != 0
    stone = (cells == ROCK) | (cells == ORE)
    above = np.roll(solid, 1, axis=1)
    below = np.roll(solid, -1, axis=1)
    side = np.roll(solid, 1, axis=0) & np.roll(solid, -1, axis=0)
    noise = (x * 17 + y * 41 + x * y * 7) % 13 - 6
    strata = np.sin(y * 0.78 + x * 0.17 + np.sin(x * 0.17) * 1.8)
    v = noise + np.floor(1.8 * strata) * 5 + np.sin(x * 0.18 + y * 0.24) * 6
    rgb[stone] = [44, 43, 60] + v[stone, None]
    rgb[stone & ~side] += [20, 18, 19]
    rgb[stone & ~below] += [19, 13, 18]
    rgb[stone & ~above] = [93, 133, 115] + noise[stone & ~above, None] * 2
    rgb[stone & ~np.roll(above, 1, axis=1) & above] += [17, 34, 23]
    rgb[stone & ~above & (noise > 0)] = [148, 176, 120]
    wood = cells == WOOD
    vertical = np.roll(wood, 3, axis=1) & np.roll(wood, -3, axis=1)
    grain = (np.where(vertical, x, y) * 7) % 11
    rgb[wood] = [117, 63, 40] + (noise + grain * 3)[wood, None]
    rgb[wood & ~above] = [219, 151, 77]
    rgb[wood & ~below] = [83, 44, 36]
    rgb[wood & (x % 8 == 0) & (y % 3 == 1)] = [61, 41, 40]
    rgb[cells == ORE] = [204, 120, 52] + noise[cells == ORE, None] * 5
    rgb[cells == LAMP] = [255, 207, 82]
    # Coordinates of one light per fixture.
    lamps = np.argwhere(
        (cells == LAMP)
        & (np.roll(cells, 1, 0) != LAMP)
        & (np.roll(cells, 1, 1) != LAMP)
    )
    return rgb, solid, lamps


def glow(rgb, x, y, r, c):
    x, y = round(x), round(y)
    a, b = max(0, x - r), max(0, y - r)
    u, v = min(x + r + 1, VIEW[0]), min(y + r + 1, VIEW[1])
    if u <= a or v <= b:
        return
    i, j = np.ogrid[a:u, b:v]
    k = np.maximum(0, 1 - ((i - x) ** 2 + (j - y) ** 2) / r**2) ** 3
    rgb[a:u, b:v] += (k[:, :, None] * c).astype(np.int16)


class Painter:
    def __init__(self, g):
        self.bg = backdrop(g.seed)
        self.canvas = pg.Surface(VIEW)
        self.pixels = np.zeros(VIEW, np.uint8)
        self.revision = -1
        x, y = np.indices(VIEW)
        self.vignette = 1 - 0.40 * ((x / 96 - 1) ** 4 + (y / 54 - 1) ** 4)
        self.vignette = self.vignette[:, :, None]

    def render(self, g, aim):
        s = self.canvas
        ox, oy = g.viewport()
        x0, y0 = ox - g.origin[0], oy - g.origin[1]
        if self.revision != g.revision:
            self.static, self.solid, self.lamps = shade(g)
            self.revision = g.revision
        bx, by = int(ox * 0.47) % 640, int(oy * 0.47) % 360
        for x in (-bx, 640 - bx):
            for y in (-by, 360 - by):
                s.blit(self.bg, (x, y))
        rgb = pg.surfarray.array3d(s).astype(np.int16)
        window = np.s_[x0 : x0 + VIEW[0], y0 : y0 + VIEW[1]]
        solid = self.solid[window]
        self.pixels.fill(0)
        fire = []
        if len(g.p):
            p = g.p
            x, y = p[:, :2].astype(int).T
            x = x - x0
            y = y - y0
            inside = (x >= 0) & (y >= 0) & (x < VIEW[0]) & (y < VIEW[1])
            x, y = x[inside], y[inside]
            m = p[inside, 4].astype(int)
            colors = PALETTE[m].copy()
            colors[p[inside, 6] == 1] = [184, 109, 56]
            colors[p[inside, 6] == 2] = [109, 91, 98]
            colors += ((x * 11 + y * 3) % 23 - 11)[:, None]
            wet = np.zeros(VIEW, bool)
            wet[x[m == WATER], y[m == WATER]] = True
            wet[1:-1] |= wet[2:] & wet[:-2]
            rgb[wet] = [19, 115, 158]
            self.pixels[wet] = 8 + WATER
            tags = p[inside, 6]
            ids = np.where(
                (m == SAND) & (tags == 1),
                5,
                np.where((m == SAND) & (tags == 2), 6, m + 8),
            )
            self.pixels[x, y] = ids
            rgb[x, y] = colors
            rgb[wet & ~np.roll(wet, 1, 1) & (self.pixels == 8 + WATER)] = [
                103,
                224,
                230,
            ]
            fire = list(
                zip(x[(m == FIRE) | (m == BURNING)], y[(m == FIRE) | (m == BURNING)])
            )
        rgb[solid] = self.static[window][solid]
        self.pixels[solid] = g.cells[window][solid]
        for body, piece in g.moving.items():
            if piece.surface is None:
                piece.surface = pg.surfarray.make_surface(piece.image)
                piece.surface.set_colorkey((0, 0, 0))
            center = body.local_to_world(
                piece.corner
                - piece.origin
                + (piece.image.shape[0] / 2, piece.image.shape[1] / 2)
            )
            rotated = pg.transform.rotate(piece.surface, -math.degrees(body.angle))
            rect = rotated.get_rect(center=(round(center.x - x0), round(center.y - y0)))
            visible = rect.clip(s.get_rect())
            if visible.width and visible.height:
                src = visible.move(-rect.x, -rect.y)
                colors = pg.surfarray.array3d(rotated.subsurface(src))
                mask = colors.any(axis=2)
                area = np.s_[visible.left : visible.right, visible.top : visible.bottom]
                rgb[area][mask] = colors[mask]
                self.pixels[area][mask] = ROCK if piece.stone else WOOD
        t = g.frame
        for x, y in self.lamps:
            glow(
                rgb,
                x - x0 + 1,
                y - y0 + 1,
                17 + round(math.sin(t * 0.16 + x)),
                [90, 49, 10],
            )
        for x, y in fire[:: max(1, len(fire) // 10)]:
            glow(rgb, x, y, 9, [64, 21, 3])
        pos = g.pos - (ox, oy)
        glow(rgb, pos.x, pos.y - 7, 20, [39, 34, 12])
        for born, point, r in g.effects:
            age = t - born
            glow(
                rgb,
                point.x - ox,
                point.y - oy,
                22,
                [max(0, 220 - age * 17), max(0, 150 - age * 14), max(0, 60 - age * 7)],
            )
        pg.surfarray.blit_array(
            s, np.clip(rgb * self.vignette, 0, 255).astype(np.uint8)
        )
        for born, point, r in g.effects:
            age = t - born
            center = point - (ox, oy)
            if age < 4:
                pg.draw.line(s, "#ffea92", pos - (0, 5), center, 2)
                pg.draw.circle(s, "#fffec4", center, max(1, 7 - age * 2))
            if age < 8:
                pg.draw.circle(s, "#ffbc4a", center, int(4 + age * 1.6), 1)
            for i in range(19):
                d = V((age + 2) * (0.43 + (i % 5) * 0.19), 0).rotate(i * 137)
                q = center + d + (0, 0.026 * age**2)
                if i >= age:
                    pg.draw.line(s, "#ffb94f", q, q + d * 0.15)
        self.diver(g, pos, aim - (ox, oy))
        return s

    def inspect(self, x, y):
        return NAMES[self.pixels[x, y]]

    def diver(self, g, pos, aim):
        s = self.canvas
        x, y = round(pos.x), round(pos.y)
        d = 1 if aim.x >= x else -1

        def rect(a, b, w, h, c):
            r = pg.draw.rect(s, c, (x + (a if d > 0 else -a - w + 1), y + b, w, h))
            self.pixels[r.left : r.right, r.top : r.bottom] = 7

        ink = "#151425"
        # Brass diving helmet, pack and a trailing scarf.
        for i in range(9):
            rect(
                -3 - i, -7 + round(math.sin(g.frame * 0.15 - i * 0.66)), 1, 2, "#ed4d3c"
            )
        if g.thrust and not g.grounded:
            for i in range(6):
                rect(
                    -3 + (i + g.frame) % 2,
                    -2 + i,
                    1,
                    1,
                    "#7ffbf4" if i < 3 else "#248ead",
                )
        for a, phase in ((-2, 0), (1, math.pi)):
            dy = round(math.sin(g.walk * 0.68 + phase)) if g.grounded else 0
            rect(a, -3, 2, 3 + dy, ink)
            rect(a, -1 + dy, 3, 1, "#ab684a")
        rect(-4, -7, 3, 5, ink)
        rect(-4, -6, 2, 3, "#46bbb9")
        rect(-3, -7, 6, 5, ink)
        rect(-2, -6, 4, 3, "#286475")
        rect(-2, -4, 4, 1, "#cb7540")
        rect(-3, -11, 7, 5, ink)
        rect(-2, -12, 5, 1, ink)
        rect(-2, -11, 5, 4, "#ec9431")
        rect(-1, -11, 4, 1, "#ffdf77")
        rect(0, -10, 4, 3, ink)
        rect(1, -10, 2, 2, "#83fff2")
        rect(-3, -7, 6, 1, "#fa5945")
        origin = V(x, y - 5)
        delta = aim - origin
        if delta.length() > 0:
            delta.scale_to_length(8)
            pg.draw.line(s, ink, origin, origin + delta, 3)
            pg.draw.line(s, "#a69585", origin, origin + delta, 1)
            pg.draw.circle(s, "#ffdf77", origin + delta, 1)
