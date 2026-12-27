"""Run check.py to exercise the actual physics kernels."""

import numpy as np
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
w.p = np.zeros((4, 7), np.float32)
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
w.p = np.zeros((3, 7), np.float32)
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
for scene in (1, 2, 3, 4):
    w = World(s, scene)
    if scene == 4:
        w.add([[50, 50], [51, 50], [100, 100], [101, 100]], 3)
        w.p[0, 4] = 2
        w.p[2, 4] = 0
        w.tick()
        assert list(w.p[:, 4]) == [3, 3, 4, 4]
        print("Ignition and steam passed")
        break
    t = time.perf_counter()
    for frame in range(240):
        if frame == 90 and scene == 2:
            w.cut((112, 140), 17, True)
        w.tick()
        assert np.isfinite(w.p).all()
        assert (w.p[:, :2] > 0).all() and (w.p[:, :2] < [W, H]).all()
        assert not w.overflow
    sand = w.p[w.p[:, 4] == 1]
    print(scene, len(w.p), "ticks/s", round(240 / (time.perf_counter() - t)))
    if len(sand):
        print(
            "sand median speed",
            np.median(np.linalg.norm(sand[:, 2:4], axis=1)),
            "below y=130",
            (sand[:, 1] > 130).sum(),
        )
