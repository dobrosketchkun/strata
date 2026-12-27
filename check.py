"""Run check.py to exercise the actual physics kernels."""

import numpy as np
import materials as mat
from main import init, PhysicsClock
from world import World, W, H
import time

for fps in (20, 30, 60, 120):
    timer = PhysicsClock()
    assert sum(timer.due(1 / fps) for _ in range(fps)) == 60
    assert timer.due(10, paused=True) == 0
    assert timer.due(10, paused=True, step=True) == 1
    assert timer.due(1 / 60) == 1
    assert timer.due(10) == 4
print("Fixed rate, pause and single-step passed")
s = init(False)
# Four lightly touching grains each have two neighbors but no support.
w = World(s, 4)
w.p = np.zeros((4, 8), np.float32)
w.p[:, 4] = 1
w.p[:, :2] = 50 + np.array([[0, 0], [0, 1], [1, 0], [1, 1]]) * 1.077
initial_y = w.p[:, 1].copy()
for _ in range(30):
    w.tick()
drop = w.p[:, 1] - initial_y
assert drop.min() > 9, drop
print("Unsupported sand fell", drop)

# Compare grains touching the left and right tiled walls with a free grain.
w = World(s, 4)
w.rock.update((x, y) for x in (99, 120) for y in range(H))
w.rebuild()
w.p = np.zeros((3, 8), np.float32)
w.p[:, 4] = 1
w.p[:, 0] = [100.51, 119.49, 110]
w.p[:, 1] = 22
for _ in range(60):
    w.tick()
assert np.allclose(w.p[:2, 1], w.p[2, 1], atol=0.01), w.p
print("Wall slide passed", w.p[:, 1])

# Drop two single-file streams against the walls. They should spread at the floor.
w.p = w.p[:0]
w.add([(x, 115 + i * 1.1) for x in (100.3, 119.7) for i in range(50)], 1)
for _ in range(180):
    w.tick()
print("Top of wall piles", w.p[:, 1].min())
assert w.p[:, 1].min() > H - 20

w = World(s)
w.cut((50, 100), 9)
assert not w.moving
w.cut((270, 100), 9)
assert len(w.moving) == 1
for _ in range(15):
    w.tick()
body = next(iter(w.moving))
body.angle = 0.15
piece = w.moving[body]
before = {
    k: body.local_to_world(tuple(np.array(k) + 0.5 - piece.origin)) for k in piece.cells
}
w.cut(before[162, 62], 11)
assert len(w.moving) == 2
for body, parts in w.moving.items():
    for key in parts.cells:
        offset = np.array(key) + 0.5 - parts.origin
        assert (body.local_to_world(tuple(offset)) - before[key]).length < 0.001
print("Sequential fracture passed")
for stone, x, y in [(False, 50, 100), (True, 30, 160)]:
    w = World(s)
    total = len(w.statics) + len(w.p)
    w.cut((x, y), 9, blast=True)
    assert (
        len(w.statics) + sum(len(m.cells) for m in w.moving.values()) + len(w.p)
        == total
    )
    assert any(m.stone == stone for m in w.moving.values())
    assert (w.p[:, 6] == (2 if stone else 1)).any()
    for _ in range(35):
        w.tick()
    assert np.isfinite(w.p).all()
    print("Shards and loose grains passed", stone, len(w.moving))
w = World(s, 4)
b = w.detach({(x, y) for x in range(20, 60) for y in range(100, 108)})
b.velocity = (0, 90)
for _ in range(55):
    w.tick()
assert b not in w.moving and len(w.p) > 0
print("Impact fracture passed")
w = World(s, 4)
w.rock.update((x, y) for x in range(40) for y in range(100, 105))
w.rebuild()
w.cut((20, 102), 7, chisel=True)
assert any(piece.stone and (39, 102) in piece.cells for piece in w.moving.values())
assert (
    len(w.p) + len(w.statics) + sum(len(piece.cells) for piece in w.moving.values())
    == 200
)
print("Stone ledge severed")
# Separate reaction pairs in zero gravity so contact times are reproducible.
w = World(s, 4)
w.params[0] = 0
pairs = [
    (mat.OIL, mat.FIRE),
    (mat.WATER, mat.FIRE),
    (mat.GAS, mat.FIRE),
    (mat.LAVA, mat.WATER),
    (mat.LAVA, mat.SNOW),
]
for i, (a, b) in enumerate(pairs):
    w.add([[40 + i * 50, 70]], a)
    w.add([[41 + i * 50, 70]], b)
initial = w.p[:, 4].copy()
w.tick()
assert np.array_equal(initial, w.p[:, 4])
for _ in range(29):
    w.tick()
assert w.p[0, 4] == mat.BURNING and w.p[3, 4] == mat.SMOKE and w.p[4, 4] == mat.FIRE, (
    w.p[:6]
)
assert w.p[7, 4] == mat.STEAM and w.p[9, 4] in (mat.WATER, mat.STEAM)
print("Delayed ignition, quenching, gas and melting passed")

w = World(s, 4)
w.rock.update((x, 50) for x in range(W))
w.rebuild()
w.add([[100, 95]], mat.SMOKE)
w.add([[210, 100]], mat.STEAM)
w.add([[150, 100]], mat.GAS)
for _ in range(360):
    w.tick()
assert w.p[0, 4] == mat.SMOKE and 51 < w.p[0, 1] < 53 and w.p[0, 5] > 15, w.p
assert w.p[1, 4] == mat.STEAM and w.p[2, 4] == mat.GAS and w.p[2, 1] < 62
w.p[1, 5] = 0.01
w.tick()
assert w.p[1, 4] == mat.WATER
print("Gas containment, smoke lifetime and condensation passed")

w = World(s, 4)
w.wood.update((x, y) for x in range(60, 65) for y in range(110, H))
w.rebuild()
w.fill(52, 160, 8, 15, mat.LAVA)
for _ in range(30):
    w.tick()
assert len(w.wood) == 350
for _ in range(100):
    w.tick()
assert len(w.wood) < 350, len(w.wood)
print("Sustained wood heating passed")

for scene in (1, 2, 3, 5):
    w = World(s, scene)
    t = time.perf_counter()
    for frame in range(240):
        if frame == 90 and scene == 2:
            w.cut((112, 140), 17, True)
        w.tick()
        assert np.isfinite(w.p).all()
        assert (w.p[:, :2] > 0).all() and (w.p[:, :2] < [W, H]).all()
        assert not w.overflow
    if scene == 5:
        assert (w.p[:, 4] == mat.BURNING).any() and (w.p[:, 4] == mat.SMOKE).any()
    sand = w.p[(w.p[:, 4] == mat.SAND) & (w.p[:, 6] == 0)]
    print(scene, len(w.p), "ticks/s", round(240 / (time.perf_counter() - t)))
    if len(sand):
        print(
            "sand median speed",
            np.median(np.linalg.norm(sand[:, 2:4], axis=1)),
            "below y=130",
            (sand[:, 1] > 130).sum(),
        )
