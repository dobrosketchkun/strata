"""The Sump — procedural mine and gameplay. All persistent coordinates are integer
chunk keys or local particle offsets. Only the moving window enters the solver."""

from functools import lru_cache
import math
from pathlib import Path
import zlib

import numpy as np
import pygame as pg
import pymunk as pm

from level_lab import CH, CW, Level, PARAMS, empty
from materials import SAND, WATER, OIL, FIRE, SMOKE, SPARK, LAVA
from solver import LIMIT, TILE
from solids import groups, mesh, rectangle
from world import RigidBodies

V = pg.Vector2
ROCK, WOOD, ORE, LAMP = 1, 2, 3, 4
START = (144, 96)
VIEW = (192, 108)
W, H = 6 * CW, 7 * CH
HOME = (-1, -2)


def random_for(seed, x, y):
    return np.random.default_rng([v % 2**32 for v in (seed, x, y)])


def noise(seed, x, y, sx, sy):
    """Smooth value noise sampled in world space, including negative coordinates."""
    i, u = np.divmod(x, sx)
    j, v = np.divmod(y, sy)
    u, v = u / sx, v / sy
    u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v)
    # Hash only lattice corners, even when sampling warped coordinates.
    a, b = int(i.min()), int(j.min())
    ix = np.arange(a, int(i.max()) + 2, dtype=np.int64)[:, None]
    iy = np.arange(b, int(j.max()) + 2, dtype=np.int64)
    h = (ix * 374761393 + iy * 668265263 + (seed % 2**32) * 1274126177) & 0xFFFFFFFF
    h = ((h ^ (h >> 13)) * 1274126177) & 0xFFFFFFFF
    z = (h ^ (h >> 16)) / 2147483648 - 1
    i, j = i.astype(int) - a, j.astype(int) - b
    return (1 - v) * ((1 - u) * z[i, j] + u * z[i + 1, j]) + v * (
        (1 - u) * z[i, j + 1] + u * z[i + 1, j + 1]
    )


def caves(seed, x, y):
    # Fold narrow fissures through broad caverns. Two families of winding
    # passages keep the mine traversable even in dense regions.
    dx = noise(seed + 1, x, y, 74, 97)
    dy = noise(seed + 2, x, y, 96, 65)
    grain = noise(seed + 3, x, y, 9, 7)
    rough = noise(seed + 4, x, y, 3, 3)
    u = x + 32 * dx + 5 * grain
    v = y + 28 * dy + 4 * grain
    fault = noise(seed + 5, u, v, 90, 62)
    mass = noise(seed + 6, u, v, 145, 116)
    edge = grain * 0.08 + rough * 0.04
    open_rock = (abs(fault) < 0.095 + edge) | (mass + fault * 0.34 + edge > 0.52)
    horizontal = y - 68 - 69 * noise(seed + 7, x, 0 * y, 119, 1) - 16 * dy
    vertical = x - 179 - 88 * noise(seed + 8, 0 * x, y, 1, 143) - 21 * dx
    open_rock |= abs((horizontal + 121) % 242 - 121) < 23 + 10 * dx + edge * 48
    open_rock |= abs((vertical + 157) % 314 - 157) < 18 + 8 * dy + edge * 35
    vein = noise(seed + 9, x + y * 2, y, 17, 14)
    ore = (abs(vein) < 0.14) & (grain + rough * 0.45 > 0.46)
    sediment = ~open_rock & (noise(seed + 10, u, v, 44, 16) + edge > 0.72)
    return np.where(open_rock | sediment, 0, np.where(ore, ORE, ROCK)).astype(
        np.uint8
    ), sediment


@lru_cache(maxsize=512)
def candidate(seed, i, j):
    rng = random_for(seed + 73, i, j)
    return (
        i * 144 + int(rng.integers(144)),
        j * 114 + int(rng.integers(114)),
        float(rng.random()),
        int(rng.integers(6)),
    )


def sites(seed, x0, y0, w, h):
    # Neighbour priority eliminates overlapping landmarks without depending
    # on which chunk was visited first. Reserve the landing and its approaches.
    for i in range((x0 - 72) // 144, (x0 + w + 72) // 144 + 1):
        for j in range((y0 - 67) // 114, (y0 + h + 67) // 114 + 1):
            x, y, rank, kind = candidate(seed, i, j)
            if not (x0 - 72 <= x < x0 + w + 72 and y0 - 67 <= y < y0 + h + 67):
                continue
            if abs(x - 154) < 168 and -132 < y - 80 < 154:
                continue
            if any(
                r > rank and abs(x - a) < 146 and abs(y - b) < 134
                for k in range(i - 2, i + 3)
                for row in range(j - 2, j + 3)
                for a, b, r, _ in [candidate(seed, k, row)]
            ):
                continue
            yield x, y, kind
    if x0 < 250 and x0 + w > 55 and y0 < 168 and y0 + h > 5:
        yield 154, 80, -1


def landmark(seed, cx, cy, kind, x, y, rock, fill):
    """Stamp one world-space feature, clipped to the requested region."""
    rng = random_for(seed, cx, cy)
    u, v = x - cx, y - cy
    if kind >= 0 and rng.random() < 0.5:
        u = -u

    def paint(mask, m):
        rock[mask] = m
        fill[mask] = -1

    def rect(a, b, w, h, m=WOOD):
        paint((u >= a) & (u < a + w) & (v >= b) & (v < b + h), m)

    def bin_at(a, b, w, h, m):
        rect(a, b, w, h, 0)
        rect(a, b, 3, h)
        rect(a + w - 3, b, 3, h)
        rect(a, b + h, w, 3)
        fill[(u >= a + 3) & (u < a + w - 3) & (v >= b + 3) & (v < b + h)] = m
        rect(a, b - 2, 3, 3, LAMP)

    def bridge(a, b, w):
        rect(a, b, w, 2)
        for k in range(11):
            rect(a + k, b + 2 + k, 3, 2)
            rect(a + w - 3 - k, b + 2 + k, 3, 2)
        for t in (a + 7, a + w - 10):
            rect(t + 1, b + 2, 1, 5)
            rect(t, b + 7, 3, 3, LAMP)

    if kind == -1:
        # A single loading dock at spawn, with a drop into the natural cave.
        paint((u / 94) ** 2 + ((v + 10) / 46) ** 2 < 1, 0)
        rect(-73, -31, 161, 47, 0)
        ledge = (
            (abs(u - 30) > 17)
            & (u >= -78)
            & (u < 88)
            & (v >= 16)
            & (v < 39 + 9 * np.cos(u / 9) + 6 * np.sin(u / 4))
        )
        rock[ledge] = ROCK
        paint((abs(u - 30 - 0.16 * (v - 16)) <= 18) & (v >= 16) & (v < 86), 0)
        bridge(9, 14, 42)
        bin_at(-67, -28, 36, 21, SAND)
        bin_at(54, -13, 27, 22, WATER)
        for a in (-66, -35, 55, 77):
            rect(a, -4 if a < 0 else 12, 3, 21 if a < 0 else 5)
        return
    radius = int(rng.integers(41, 66))
    wave = 2 * np.sin(u / 5) + 1.3 * np.cos(v / 4)

    def footing(a, b, w, sign=1):
        depth = (v - b) * sign
        paint(
            (abs(v) < 67)
            & (abs(u) < 72)
            & (depth >= 0)
            & (depth < 33 + 3 * wave)
            & (abs(u - a) < w - depth * 0.33 + wave),
            ROCK,
        )

    if kind == 0:
        # Buried, pressurized-looking mineral pockets with a thin rock rind.
        d = ((u + 6 * np.sin(v / 9)) / (radius * 0.68)) ** 2 + (
            (v + 4 * np.sin(u / 12)) / 22
        ) ** 2
        rock[d < 1.18 + wave * 0.04] = ROCK
        pocket = d < 0.83 + wave * 0.04
        paint(pocket, 0)
        fill[pocket & (v > -13)] = rng.choice([LAVA, OIL, WATER])
    elif kind == 1:
        # Terraced powder magazine with a stair of separate charges.
        paint((u / 64) ** 2 + ((v + 3) / 45) ** 2 < 1, 0)
        steps = int(rng.integers(2, 6))
        footing(0, 23, steps * 11)
        for k in range(steps):
            a, b = -steps * 11 + 22 * k, 16 - int(36 * k / (steps - 1))
            rect(a, b, 23, 26 - b, ROCK)
            bin_at(a + 2, b - 15, 18, 12, SPARK if k % 2 == 0 else OIL)
    elif kind == 2:
        # Long broken viaduct across a steep twisting fissure.
        paint((abs(u - 9 * np.sin(v / 20)) < radius - 13 + wave) & (abs(v) < 64), 0)
        paint((u / (radius + 4)) ** 2 + ((v + 10) / 29) ** 2 < 1, 0)
        for a in (-radius, radius - 9):
            rect(a, 0, 10, 25, ROCK)
            footing(a + 4, 3, 10)
        bridge(-radius, 0, 2 * radius)
        if rng.random() < 0.65:
            rect(-9, -1, int(rng.integers(12, 29)), 9, 0)
    elif kind == 3:
        # Hanging ore skip. Shoot its suspension or drain it through the base.
        paint((u / 48) ** 2 + (v / 58) ** 2 < 1, 0)
        footing(0, -23, 32, -1)
        span = int(rng.integers(12, 26))
        for a in (-span + 1, span - 3):
            rect(a, -49, 2, 48)
        bin_at(
            -span,
            -12,
            2 * span,
            int(rng.integers(16, 36)),
            rng.choice([SAND, SPARK, WATER]),
        )
    elif kind == 4:
        # A deep flooded bowl with a wooden sluice on one side.
        d = (u / radius) ** 2 + (v / 38) ** 2
        rock[(d < 1.2) & (v >= -5)] = ROCK
        footing(0, 23, radius * 0.75)
        paint(d < 0.94, 0)
        fill[(d < 0.94) & (v >= -3)] = rng.choice([WATER, WATER, OIL, LAVA])
        rect(radius - 16, -8, 23, 25, 0)
        rect(radius - 15, -8, 4, 27)
        rect(radius - 15, -11, 4, 3, LAMP)
    else:
        # Tall pump house, with staggered floors and a leaking upper cistern.
        paint((u / 53) ** 2 + (v / 65) ** 2 < 1, 0)
        footing(0, 39, 38)
        rect(-34, 39, 69, 9, ROCK)
        for a in (-30, 29):
            rect(a, -37, 3, 79)
        for k in range(int(rng.integers(2, 5))):
            length = int(rng.integers(33, 50))
            a, b = (-30 if k % 2 else 32 - length), -31 + k * 21
            rect(a, b, length, 3)
            rect(a + 18, b + 3, 3, 3, LAMP)
        bin_at(-8, -48, 29, 14, WATER)
        rect(-3, -34, 4, 6, 0)


def region(seed, x0, y0, w, h):
    x, y = np.ogrid[x0 : x0 + w, y0 : y0 + h]
    rock, sediment = caves(seed, x, y)
    fill = np.full(rock.shape, -1, np.int16)
    fill[sediment] = SAND
    for cx, cy, kind in sites(seed, x0, y0, w, h):
        landmark(seed, cx, cy, kind, x, y, rock, fill)
    return rock, fill


def generate(seed, key):
    cx, cy = key
    block, matter = region(seed, cx * CW, cy * CH, CW, CH)
    coords = np.argwhere((matter >= 0) & (block == 0))
    if not len(coords):
        return block, empty()
    rng = random_for(seed, cx, cy)
    p = np.zeros((len(coords), 8), np.float32)
    p[:, :2] = coords + rng.uniform(0.47, 0.53, coords.shape)
    p[:, 4] = matter[tuple(coords.T)]
    p[:, 5] = rng.uniform(0, 0.06, len(p))
    return block, p


class Archive:
    """Cold chunks live in a temporary directory unique to this run."""

    def __init__(self, root):
        self.root = Path(root)

    def file(self, key):
        return self.root / f"{key[0]}_{key[1]}.bin"

    def __contains__(self, key):
        return self.file(key).is_file()

    def __getitem__(self, key):
        data = zlib.decompress(self.file(key).read_bytes())
        cells = np.frombuffer(data, np.uint8, count=CW * CH).reshape(CW, CH)
        particles = np.frombuffer(data, np.float32, offset=CW * CH).reshape(-1, 8)
        return cells, particles

    def update(self, outgoing):
        for k, (cells, p) in outgoing.items():
            self.file(k).write_bytes(zlib.compress(cells.tobytes() + p.tobytes(), 1))

    def pop(self, key, default=None):
        self.file(key).unlink(missing_ok=True)


@lru_cache(maxsize=128)
def chunk_boxes(data):
    cells = np.frombuffer(data, np.uint8).reshape(CW, CH)
    # Pack the interior in bulk. Only irregular edges need greedy meshing.
    tiles = (cells != 0).reshape(CW // TILE, TILE, CH // TILE, TILE)
    full = tiles.all(axis=(1, 3))
    edges = (tiles & ~full[:, None, :, None]).reshape(CW, CH)
    detail = list(mesh(set(map(tuple, np.argwhere(edges).tolist()))))
    centers = (np.argwhere(full) + 0.5) * TILE
    boxes = np.zeros((len(centers) + len(detail), 8), np.float32)
    boxes[:, 4] = 1
    boxes[: len(centers), :2] = centers
    boxes[: len(centers), 6:] = TILE / 2
    for i, (x, y, w, h) in enumerate(detail, len(centers)):
        boxes[i] = (x + w / 2, y + h / 2, 0, 0, 1, 0, w / 2, h / 2)
    return boxes


class Mine(Level, RigidBodies):
    def __init__(self, solver, seed, root):
        self.init_bodies(W, H)
        self.space.gravity = (0, PARAMS[0])
        self.frozen = {}
        self.contacts = {}
        self.terrain_boxes = {}
        self.player = pm.Body(body_type=pm.Body.KINEMATIC)
        self.player_shape = pm.Poly.create_box(self.player, (4.7, 9.8))
        self.player_shape.friction = 0.8
        self.space.add(self.player, self.player_shape)
        self.seed = seed
        self.rng = np.random.default_rng(seed % 2**32)
        self.effects = []
        self.revision = 0
        self.frame = 0
        self.pos = V(START)
        self.vel = V()
        self.grounded = False
        self.flight = False
        self.cooldown = 0
        self.blocked = False
        self.facing = 1
        self.walk = 0.0
        self.thrust = False
        self.camera = V(START) - V(0, 16)
        super().__init__(
            solver, lambda key: generate(seed, key), cell_dtype=np.uint8, anchor=HOME
        )
        self.saved = Archive(root)

    def shift(self, anchor):
        old = self.origin
        if not super().shift(anchor):
            return False
        if old == self.origin:
            return True
        # Store each body once by its center, even if it spans several chunks.
        delta = pm.Vec2d(*old) - self.origin
        for body, piece in list(self.moving.items()):
            pos = body.position + delta
            if 0 <= pos.x < W and 0 <= pos.y < H:
                body.position = pos
                self.space.reindex_shapes_for_body(body)
            else:
                world = body.position + old
                key = (int(world.x // CW), int(world.y // CH))
                self.frozen.setdefault(key, []).append(
                    (
                        piece.cells,
                        piece.stone,
                        world,
                        body.angle,
                        body.velocity,
                        body.angular_velocity,
                    )
                )
                self.space.remove(*body.shapes, body)
                del self.moving[body]
        for key in self.active:
            for cells, stone, pos, angle, vel, spin in self.frozen.pop(key, ()):
                body = self.detach(cells, stone)
                body.position, body.angle = pos - self.origin, angle
                body.velocity, body.angular_velocity = vel, spin
                self.space.reindex_shapes_for_body(body)
        self.geometry_dirty = True
        return True

    def terrain_contacts(self):
        # Pymunk only needs static colliders near moving pieces. The particle
        # solver still sees the entire active window.
        needed = set()
        for body, piece in self.moving.items():
            x, y = body.position
            r = math.hypot(*piece.image.shape[:2]) + 5
            for i in range(
                max(0, int((x - r) // CW)), min(W // CW, int((x + r) // CW) + 1)
            ):
                for j in range(
                    max(0, int((y - r) // CH)), min(H // CH, int((y + r) // CH) + 1)
                ):
                    needed.add((i * CW, j * CH))
        for key in self.contacts.keys() - needed:
            self.space.remove(*self.contacts.pop(key))
        for x, y in needed - self.contacts.keys():
            shapes = []
            for cx, cy, _, _, _, _, a, b in self.terrain_boxes[x, y].tolist():
                _, shape, _, _ = rectangle(
                    self.space,
                    self.space.static_body,
                    (cx - a, cy - b, 2 * a, 2 * b),
                    pm.Vec2d(0, 0),
                )
                shapes.append(shape)
            self.contacts[x, y] = shapes

    def release_beams(self):
        beams = (self.cells == WOOD) | (self.cells == LAMP)
        rock = (self.cells == ROCK) | (self.cells == ORE)
        supported = (
            np.roll(rock, 1, 0)
            | np.roll(rock, -1, 0)
            | np.roll(rock, 1, 1)
            | np.roll(rock, -1, 1)
        )
        supported[[0, -1], :] = True
        supported[:, [0, -1]] = True
        for group in groups(map(tuple, np.argwhere(beams).tolist())):
            if any(supported[i, j] for i, j in group):
                continue
            self.cells[tuple(np.array(list(group)).T)] = 0
            if len(group) < 5:
                self.debris(group, False, lambda p: p, lambda p: pm.Vec2d(0, 0), None)
            else:
                self.detach(group)

    def remesh(self):
        # Reuse local geometry for all unchanged chunks during streaming and edits.
        chunks = []
        for x in range(0, W, CW):
            for y in range(0, H, CH):
                boxes = chunk_boxes(self.cells[x : x + CW, y : y + CH].tobytes()).copy()
                boxes[:, :2] += (x, y)
                if (x, y) in self.contacts and not np.array_equal(
                    boxes, self.terrain_boxes[x, y]
                ):
                    self.space.remove(*self.contacts.pop((x, y)))
                self.terrain_boxes[x, y] = boxes
                chunks.append(boxes)
        chunks.append(np.array([[0, 0, 0, 0, 1, 0, 2.35, 5]], np.float32))
        self.fixed = np.concatenate(chunks)
        self.geometry_dirty = True
        self.revision += 1

    def center_window(self):
        # Hysteresis avoids reloading every frame at a chunk boundary.
        x, y = self.pos - self.origin
        ax, ay = self.origin[0] // CW, self.origin[1] // CH
        # Keep a half-chunk of slack plus a dead band on either side.
        if abs(x - W / 2) > CW / 2 + 10:
            ax = round((self.pos.x - W / 2) / CW)
        if abs(y - H / 2) > CH / 2 + 10:
            ay = round((self.pos.y - H / 2) / CH)
        self.blocked = not self.shift((ax, ay))

    def viewport(self):
        return (
            round(self.camera.x) - VIEW[0] // 2,
            round(self.camera.y) - VIEW[1] // 2,
        )

    def solid(self, pos):
        x, y = pos - self.origin
        i, j = math.floor(x), math.ceil(y)
        return (
            i < 3
            or i >= W - 3
            or j < 11
            or j > H
            or self.cells[i - 2 : i + 3, j - 10 : j].any()
        )

    def move_player(self, axis, lift, down, fly):
        self.center_window()
        self.thrust = fly is not None or lift or self.flight
        if fly is not None:
            delta = V(fly) - (self.pos - (0, 5))
            self.vel = self.vel.lerp(
                delta * min(5, 60 / max(delta.length(), 0.01)), 0.24
            )
        else:
            target = axis * (56 if self.thrust else 43)
            self.vel.x += (target - self.vel.x) * 0.35
            if self.flight or lift:
                self.vel.y += (55 * (int(down) - int(lift)) - self.vel.y) * 0.26
            else:
                self.vel.y = min(85, self.vel.y + (5 if down else 2.9))
        if abs(self.vel.x) > 2:
            self.facing = 1 if self.vel.x > 0 else -1
        for _ in range(2):
            standing = False
            p = self.pos + (self.vel.x / 120, 0)
            if self.solid(p):
                if self.grounded and not self.solid(p - (0, 2)):
                    self.pos = p - (0, 2)
                else:
                    self.vel.x = 0
            else:
                self.pos = p
            p = self.pos + (0, self.vel.y / 120)
            # Land on detached platforms while still letting the kinematic
            # player push pieces sideways or lift them from below.
            if self.moving and self.vel.y >= 0:
                x, y = self.pos - self.origin
                feet = [
                    result.point.y + self.origin[1]
                    for offset in (-1.8, 0, 1.8)
                    for result in self.space.segment_query(
                        (x + offset, y - 0.25),
                        (x + offset, p.y - self.origin[1] + 0.05),
                        0,
                        pm.ShapeFilter(),
                    )
                    if result.shape.body in self.moving and result.normal.y < -0.5
                ]
                if feet and not self.solid(V(p.x, min(feet))):
                    self.pos.y = min(feet)
                    self.vel.y = 0
                    standing = True
                    continue
            if self.solid(p):
                if self.vel.y > 0:
                    self.pos.y = math.ceil(self.pos.y)
                self.vel.y = 0
            else:
                self.pos = p
        self.grounded = standing or self.solid(self.pos + (0, 0.15))
        if self.grounded:
            self.walk += abs(self.vel.x) / 60
        self.camera = self.camera.lerp(self.pos - (0, 13), 0.15)
        for k, n in enumerate(VIEW):
            self.camera[k] = max(
                self.origin[k] + n / 2,
                min(self.origin[k] + (W, H)[k] - n / 2, self.camera[k]),
            )

    def emit(self, coords, material, center, strength, tag=2):
        coords = np.asarray(coords)[: LIMIT - len(self.p)]
        if not len(coords):
            return
        new = np.zeros((len(coords), 8), np.float32)
        new[:, :2] = np.clip(coords, 0.6, [W - 0.6, H - 0.6])
        d = new[:, :2] - center
        new[:, 2:4] = d / np.maximum(1, np.linalg.norm(d, axis=1)[:, None]) * strength
        new[:, 3] -= 15
        new[:, 4] = material
        new[:, 5] = (
            self.rng.uniform(0.5, 1.35, len(coords))
            if material == FIRE
            else self.rng.uniform(0, 0.06, len(coords))
        )
        if material == SAND:
            new[:, 6] = tag
        self.p = np.concatenate((self.p, new))

    def blast(self, point, r=10):
        local = V(point) - self.origin
        x, y = local
        if not (0 <= x < W and 0 <= y < H):
            return
        self.effects.append((self.frame, V(point), r))
        if len(self.p):
            d = self.p[:, :2] - local
            dist = np.linalg.norm(d, axis=1)
            self.p[:, 2:4] += (
                d
                / np.maximum(0.1, dist[:, None])
                * np.maximum(0, 115 - dist[:, None] * 38 / r)
            )
            lit = (self.p[:, 4] == SPARK) & (dist < r + 3)
            self.p[lit, 7] = 1
        center = pm.Vec2d(x, y)
        for body, piece in list(self.moving.items()):
            d = body.position - center
            if d.length < 4 * r:
                body.apply_impulse_at_world_point(
                    d.normalized() * max(0, 70 - d.length * 18 / r) * body.mass, center
                )
            self.damage_body(body, body.world_to_local(center) + piece.origin, r, 48)
        reach = int(2 * r + 8)
        a, b = max(0, int(x) - reach), max(0, int(y) - reach)
        part = self.cells[a : int(x) + reach + 1, b : int(y) + reach + 1]
        wood = (part == WOOD) | (part == LAMP)
        wood_cells = set(map(tuple, (np.argwhere(wood) + (a, b)).tolist()))
        cut = (
            self.break_patch(wood_cells, center, r, False, 36) if wood_cells else set()
        )
        if cut:
            self.cells[tuple(np.array(list(cut)).T)] = 0
        u, v = np.indices(part.shape)
        hit = ((part == ROCK) | (part == ORE)) & (
            (u + a - x) ** 2 + (v + b - y) ** 2
            < (r + self.rng.uniform(-1, 1, part.shape)) ** 2
        )
        rubble = np.argwhere(hit) + (a + 0.5, b + 0.5)
        part[hit] = 0
        if len(rubble) or cut:
            self.release_beams()
            self.remesh()
            self.emit(rubble[::4], SAND, local, 58)
        self.emit(self.rng.normal((x, y), 1.6, (14, 2)), FIRE, local, 21)

    def shoot(self, target):
        muzzle = self.pos - (0, 5)
        d = V(target) - muzzle
        self.facing = 1 if d.x > 0 else -1
        if self.moving and d.length_squared():
            for result in self.space.segment_query(
                tuple(muzzle - self.origin),
                tuple(muzzle + d - self.origin),
                0,
                pm.ShapeFilter(),
            ):
                if result.shape.body in self.moving:
                    candidate = V(result.point) + self.origin - muzzle
                    if candidate.length_squared() < d.length_squared():
                        d = candidate
        n = max(1, int(math.ceil(d.length() * 2)))
        for i in range(1, n + 1):
            hit = muzzle + d * (i / n)
            x, y = hit - self.origin
            if not (0 <= x < W and 0 <= y < H):
                break
            if self.cells[int(x), int(y)]:
                break
        self.blast(hit)
        self.cooldown = 13

    def tick_game(self, axis=0, lift=False, down=False, fly=None, aim=None):
        self.frame += 1
        self.effects = [e for e in self.effects if self.frame - e[0] < 19]
        self.move_player(axis, lift, down, fly)
        self.cooldown = max(0, self.cooldown - 1)
        if aim is not None and not self.cooldown:
            self.shoot(aim)
        self.collision_boxes()
        self.impulses = np.zeros((len(self.boxes), 2), np.float32)
        self.player.position = tuple(self.pos - self.origin - (0, 5))
        self.boxes[len(self.fixed) - 1, :4] = (*self.player.position, *self.vel)
        super().tick(PARAMS)
        self.transfer_impulses(self.boxes, self.impulses)
        if len(self.p):
            if self.frame % 4 == 0 and (self.p[:, 4] == SPARK).any():
                self.solver.react(self.p, self.boxes, self.frame // 4)
                lit = np.flatnonzero((self.p[:, 4] == SPARK) & (self.p[:, 7] > 0))
                if len(lit):
                    point = self.p[lit[0], :2].copy()
                    burn = (self.p[:, 4] == SPARK) & (
                        np.linalg.norm(self.p[:, :2] - point, axis=1) < 12
                    )
                    self.p[burn, 4] = FIRE
                    self.p[burn, 5] = 1
                    self.p[burn, 7] = 0
                    self.blast(V(point) + self.origin, 12)
            expired = (self.p[:, 4] == SMOKE) & (self.p[:, 5] <= 0)
            if expired.any():
                self.p = self.p[~expired]

        if self.moving or self.contacts:
            self.terrain_contacts()
            self.step_bodies()
