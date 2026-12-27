"""Pixel solids. Only the collision mesh is coalesced into small rectangles."""

from dataclasses import dataclass
import pymunk as pm
import numpy as np
from solver import TILE

NEIGHBORS = ((1, 0), (-1, 0), (0, 1), (0, -1))


def groups(cells):
    todo = set(cells)
    while todo:
        start = todo.pop()
        group, queue = {start}, [start]
        while queue:
            x, y = queue.pop()
            for a, b in NEIGHBORS:
                key = x + a, y + b
                if key in todo:
                    todo.remove(key)
                    group.add(key)
                    queue.append(key)
        yield group


def mesh(cells):
    remaining = set(cells)
    for x, y in sorted(cells):
        if (x, y) not in remaining:
            continue
        w = h = 1
        while w < TILE and (x + w, y) in remaining:
            w += 1
        while h < TILE and all((i, y + h) in remaining for i in range(x, x + w)):
            h += 1
        remaining.difference_update(
            (i, j) for i in range(x, x + w) for j in range(y, y + h)
        )
        yield x, y, w, h


def rectangle(space, body, rect, origin):
    x, y, w, h = rect
    pos = pm.Vec2d(x + w / 2, y + h / 2) - origin
    shape = pm.Poly(
        body,
        [pos + (a * w / 2, b * h / 2) for a, b in [(-1, -1), (1, -1), (1, 1), (-1, 1)]],
    )
    shape.friction = 0.82
    space.add(shape)
    return pos, shape, w / 2, h / 2


def vertical_grain(cells, x, y):
    return sum((x, y + i) in cells for i in (-7, 7, -4, 4)) > sum(
        (x + i, y) in cells for i in (-7, 7, -4, 4)
    )


def texture(cells, stone):
    # Local coordinates keep the grain attached to a fragment as it turns.
    keys = np.array(list(cells), int)
    x, y = keys.T
    mask = np.zeros((int(x.max()) + 15, int(y.max()) + 15), np.int8)
    mask[x + 7, y + 7] = 1
    noise = ((x * 73 + y * 151 + x * y * 43) % 61) - 30
    if stone:
        shade = (
            noise * 0.56
            + 10 * np.sin(x * 0.59 + y * 0.78 + np.sin(x * 0.8))
            + 7 * np.cos(x * 0.39 - y * 0.33)
        )
        base = [81, 98, 118]
    else:
        vertical = (
            sum(mask[x + 7, y + i] - mask[x + i, y + 7] for i in (0, 14, 3, 11)) > 0
        )
        a, b = np.where(vertical, y, x), np.where(vertical, x, y)
        wave = b + 0.65 * np.sin(a * 0.12 + b * 0.13) + 0.35 * np.sin(a * 0.29)
        shade = 18 * np.sin(wave * 2.6) + noise * 0.28 + 9 * np.sin(wave * 0.96)
        base = [178, 108, 56]
    edge = 35 * (1 - mask[x + 7, y + 6]) - 29 * (1 - mask[x + 7, y + 8])
    return (x, y), np.clip(base + (shade + edge)[:, None], 0, 255).astype(np.uint8)


@dataclass
class Piece:
    cells: set
    stone: bool
    origin: pm.Vec2d
    boxes: list
    image: np.ndarray
    corner: pm.Vec2d
    surface: object = None


def sprite(cells, stone):
    (x, y), colors = texture(cells, stone)
    image = np.zeros((np.ptp(x) + 1, np.ptp(y) + 1, 3), np.uint8)
    image[x - x.min(), y - y.min()] = colors
    return image, pm.Vec2d(int(x.min()), int(y.min()))


def fracture(cells, point, r, stone, rng):
    """Split the contact patch into coarse chips or long, narrow splinters."""
    px, py = point
    vertical = not stone and vertical_grain(cells, round(px), round(py))
    scale = np.array(
        [1.0, 1.0] if stone else ([1.0, 0.53] if vertical else [0.53, 1.0])
    )
    reach = r * (0.85 if stone else 1.02)
    coords = np.array(sorted(cells))
    d = (coords + 0.5 - point) * scale
    radius = np.linalg.norm(d, axis=1)
    # Correlated edge variation makes contiguous cracks along fibers.
    edge = (
        1
        + 0.15 * np.sin(d[:, 0] * 1.3 + d[:, 1] * 0.56)
        + 0.12 * np.sin(d[:, 1] * 2.37)
    )
    selected = radius < reach * edge
    if not selected.any():
        return set(), [], set()
    coords = coords[selected]
    metric = d[selected].copy()
    if not stone:
        metric[:, int(vertical)] *= 0.48
    count = max(1, min(40, len(coords) // (19 if stone else 25)))
    seeds = metric[rng.choice(len(coords), count, replace=False)]
    labels = np.argmin(((metric[:, None] - seeds) ** 2).sum(2), axis=1)
    buckets = [set() for _ in seeds]
    dust = set()
    for key, label, dist in zip(map(tuple, coords.tolist()), labels, radius[selected]):
        if dist < reach * 0.32:
            dust.add(key)
        else:
            buckets[label].add(key)
    pieces = []
    for bucket in buckets:
        for g in groups(bucket):
            if len(g) < (7 if stone else 5):
                dust.update(g)
            else:
                pieces.append(g)
    return set(map(tuple, coords.tolist())), pieces, dust
