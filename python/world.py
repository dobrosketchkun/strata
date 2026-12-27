import numpy as np
import pymunk as pm
import materials as mat
from solver import W, H, TILE, LIMIT, DT
from materials import WATER, SAND, OIL, FIRE, SMOKE, GAS, LAVA, SNOW, BURNING, LIFETIMES


from solids import NEIGHBORS, groups, Piece, mesh, rectangle, sprite, texture, fracture


T = TILE


class RigidBodies:
    def init_bodies(self, width, height):
        self.bounds = width, height
        self.space = pm.Space()
        self.space.iterations = 16
        self.space.collision_slop = 0.06
        self.impacts = {}
        self.space.on_collision(1, None, begin=self.contact)
        self.geometry_dirty = True
        self.moving = {}
        corners = [(0, 0), (width, 0), (width, height), (0, height), (0, 0)]
        for a, b in zip(corners, corners[1:]):
            wall = pm.Segment(self.space.static_body, a, b, 0.1)
            wall.friction = 0.8
            self.space.add(wall)

    def add(self, points, m):
        points = np.asarray(points)[: LIMIT - len(self.p)]
        if not len(points):
            return
        new = np.zeros((len(points), 8), np.float32)
        new[:, :2] = points + self.rng.uniform(-0.025, 0.025, points.shape)
        new[:, :2] = np.clip(new[:, :2], 0.51, np.subtract(self.bounds, 0.51))
        new[:, 4] = m
        # Slot 5 holds a persistent wall-contact offset for sand, lifetime for gas.
        if m in (SAND, SNOW) or mat.ORE <= m <= mat.SPARK:
            new[:, 5] = self.rng.uniform(0, 0.06, len(points))
        elif m in LIFETIMES:
            new[:, 5] = self.rng.uniform(*LIFETIMES[m], len(points))
        self.p = np.concatenate((self.p, new))

    def detach(self, cells, stone=False, parent=None, source=None):
        body = pm.Body()
        origin = pm.Vec2d(*np.mean(list(cells), axis=0)) + (0.5, 0.5)
        body.position = origin
        if parent is not None:
            body.position = parent.local_to_world(origin - source.origin)
            body.angle = parent.angle
            body.velocity = parent.velocity_at_world_point(body.position)
            body.angular_velocity = parent.angular_velocity
        self.space.add(body)
        boxes = [rectangle(self.space, body, rect, origin) for rect in mesh(cells)]
        for _, shape, _, _ in boxes:
            if len(cells) >= 50:
                shape.collision_type = 1
            shape.mass = shape.area * (2.4 if stone else 0.56)
        self.geometry_dirty = True
        self.moving[body] = Piece(cells, stone, origin, boxes, *sprite(cells, stone))
        return body

    def contact(self, arbiter, space, data):
        # Queue damage until the space is unlocked. Only hard, closing impacts count.
        a, b = arbiter.bodies
        if not any(
            obj in self.moving and len(self.moving[obj].cells) >= 50 for obj in (a, b)
        ):
            return
        points = arbiter.contact_point_set.points
        if not points:
            return
        p = points[0].point_a
        speed = (a.velocity_at_world_point(p) - b.velocity_at_world_point(p)).dot(
            arbiter.normal
        )
        # Scale by available impact energy for light chips. Static terrain has infinite mass.
        reduced_mass = 1 / (1 / a.mass + 1 / b.mass)
        speed *= min(1.0, (reduced_mass / 28.0) ** 0.5)
        for body in (a, b):
            piece = self.moving.get(body)
            if piece and len(piece.cells) >= 50 and speed > (90 if piece.stone else 98):
                if body not in self.impacts or speed > self.impacts[body][0]:
                    self.impacts[body] = (speed, body.world_to_local(p) + piece.origin)

    def break_patch(self, cells, point, r, stone, energy, parent=None, source=None):
        # All masks are in original material coordinates, even after repeated cuts.
        hit, chunks, dust = fracture(cells, point, r, stone, self.rng)
        if not hit:
            return hit

        def world(pos):
            return parent.local_to_world(pos - source.origin) if parent else pos

        center = world(point)

        def kick(pos):
            d = pos - center
            return (
                (d.normalized() + pm.Vec2d(0, -0.35))
                * energy
                * self.rng.uniform(0.55, 1.15)
                / (1.7 if stone else 1)
            )

        for chunk in chunks:
            if len(self.moving) >= 180 or len(chunk) < 10:
                dust.update(chunk)
                continue
            body = self.detach(chunk, stone, parent, source)
            body.velocity += kick(body.position)
            body.angular_velocity += self.rng.uniform(-0.16, 0.16) * energy
        if dust:
            self.debris(dust, stone, world, kick, parent)
        return hit

    def debris(self, dust, stone, world, kick, parent):
        if dust:
            points = [world(pm.Vec2d(x + 0.5, y + 0.5)) for x, y in dust]
            start = len(self.p)
            self.add(points, 1)
            for row, pos in zip(self.p[start:], points):
                row[2:4] = kick(pos) + (
                    parent.velocity_at_world_point(pos) if parent else (0, 0)
                )
                row[6] = 2 if stone else 1

    def damage_body(self, body, point, r, energy):
        piece = self.moving[body]
        x, y = point - piece.corner
        width, height = piece.image.shape[:2]
        reach = 2.6 * r
        if x < -reach or y < -reach or x > width + reach or y > height + reach:
            return
        if energy:
            hit = self.break_patch(
                piece.cells, point, r, piece.stone, energy, body, piece
            )
        else:
            hit = {
                k
                for k in piece.cells
                if (k[0] + 0.5 - point.x) ** 2 + (k[1] + 0.5 - point.y) ** 2 <= r * r
            }
        if hit:
            for g in groups(piece.cells - hit):
                if energy and len(g) < 8:
                    self.debris(
                        g,
                        piece.stone,
                        lambda pos: body.local_to_world(pos - piece.origin),
                        lambda pos: pm.Vec2d(0, 0),
                        body,
                    )
                else:
                    self.detach(g, piece.stone, body, piece)
            self.space.remove(*body.shapes, body)
            del self.moving[body]
            self.geometry_dirty = True

    def collision_boxes(self):
        # Reuse box layout between edits. Transform every box of a body in one batch.
        if self.geometry_dirty:
            rows = []
            owners = []
            self.bodies = list(self.moving)
            for index, piece in enumerate(self.moving.values()):
                for pos, _, a, b in piece.boxes:
                    rows.append((*pos, 0, 0, 1, 0, a, b))
                    owners.append(index)
            self.owners = np.array(owners, dtype=np.int32)
            self.boxes = np.concatenate(
                [
                    np.asarray(data, np.float32).reshape(-1, 8)
                    for data in (self.fixed, rows)
                ]
            )
            if not len(self.boxes):
                self.boxes = np.array([(-50, -50, 0, 0, 1, 0, 1, 1)], np.float32)
            self.offsets = self.boxes[len(self.fixed) :, :2].copy()
            self.geometry_dirty = False
        if self.bodies:
            state = np.array(
                [
                    (*b.position, *b.velocity, *b.rotation_vector, b.angular_velocity)
                    for b in self.bodies
                ],
                np.float32,
            )
            x, y, vx, vy, c, s, w = state[self.owners].T
            a, b = self.offsets.T
            dx, dy = c * a - s * b, s * a + c * b
            boxes = self.boxes[len(self.fixed) :]
            boxes[:, 0], boxes[:, 1] = x + dx, y + dy
            boxes[:, 2], boxes[:, 3] = vx - w * dy, vy + w * dx
            boxes[:, 4], boxes[:, 5] = c, s
        return self.boxes

    def transfer_impulses(self, boxes, impulse):
        if self.bodies:
            dynamic = impulse[len(self.fixed) :]
            for i in np.flatnonzero(dynamic.any(axis=1)):
                body = self.bodies[self.owners[i]]
                body.apply_impulse_at_world_point(
                    tuple(dynamic[i]), tuple(boxes[len(self.fixed) + i, :2])
                )

    def step_bodies(self):
        for body in self.moving:
            if body.velocity.length > 100:
                body.velocity = body.velocity.normalized() * 100
            body.angular_velocity = max(-8, min(8, body.angular_velocity))
        for _ in range(3):
            self.space.step(DT)

        for body, (speed, point) in self.impacts.items():
            if body in self.moving:
                self.damage_body(body, point, min(8, speed * 0.05), speed * 0.23)
        self.impacts.clear()


class World(RigidBodies):
    def __init__(self, solver, scene=1):
        self.init_bodies(W, H)
        self.solver = solver
        self.static_boxes = {}
        self.statics = set()
        self.wood, self.rock, self.inert = set(), set(), set()
        self.params = [96.0, 850.0, 10.0, 0.85, 0.0, 0.0]
        self.overflow = False
        self.frame = 0
        self.heat = np.zeros((W // 4, H // 4), np.float32)
        self.p = np.empty((0, 8), np.float32)
        self.rng = np.random.default_rng(7)

        def rect(dest, x, y, w, h):
            dest.update(
                (i, j)
                for i in range(x * T, (x + w) * T)
                for j in range(y * T, (y + h) * T)
            )

        if scene == 1:
            rect(self.rock, 0, 29, 12, 7)
            rect(self.rock, 52, 29, 12, 7)
            for x in (9, 53):
                rect(self.wood, x, 14, 2, 15)
            rect(self.wood, 6, 12, 52, 2)
            self.fill(63, 132, 194, 47, 0)
            self.fill(116, 26, 80, 33, 1)
        elif scene == 2:
            rect(self.wood, 22, 10, 1, 26)
            rect(self.rock, 47, 29, 17, 7)
            self.fill(1, 51, 108, 128, 0)
            self.fill(3, 30, 100, 20, 2)
            self.detach({(x, y) for x in range(155, 200) for y in range(130, 150)})
        elif scene == 3:
            for x in range(32):
                for y in range(15 + x // 2):
                    if y >= x // 2 + 8 and x < 30:
                        rect(self.rock, x, y, 1, 1)
                        rect(self.rock, 63 - x, y, 1, 1)
            self.fill(75, 2, 170, 68, 1)
        elif scene == 5:
            # Two roof vents, a timber baffle, and a shallow oil pan.
            rect(self.rock, 0, 5, 21, 1)
            rect(self.rock, 24, 5, 16, 1)
            rect(self.rock, 43, 5, 21, 1)
            rect(self.rock, 24, 27, 2, 9)
            rect(self.rock, 42, 29, 2, 7)
            rect(self.wood, 14, 21, 1, 15)
            self.fill(3, 155, 64, 23, OIL)
            self.fill(135, 159, 68, 19, WATER)
            self.fill(232, 150, 78, 28, SNOW)
            self.fill(16, 38, 65, 12, GAS)
            self.fill(16, 152, 14, 7, FIRE)
        elif scene == 6:
            # Separate pans for the two steps of transmutation.
            for x in (0, 105, 210):
                rect(self.rock, x // 5 + 20, 22, 1, 14)
            self.fill(8, 150, 84, 28, SAND)
            self.fill(115, 150, 84, 28, mat.ORE)
            self.fill(220, 151, 84, 26, WATER)
            self.fill(231, 66, 60, 10, mat.GOLD)
        elif scene == 7:
            rect(self.rock, 0, 5, 29, 1)
            rect(self.rock, 35, 5, 29, 1)
            rect(self.rock, 31, 22, 2, 14)
            self.fill(5, 144, 145, 35, WATER)
            self.fill(171, 144, 144, 35, mat.GEL)
        elif scene == 8:
            # A suspended bridge over a chain of charges.
            rect(self.rock, 0, 17, 4, 19)
            rect(self.rock, 60, 17, 4, 19)
            rect(self.wood, 4, 17, 56, 2)
            rect(self.wood, 4, 32, 56, 1)
            self.fill(30, 152, 260, 6, mat.SPARK)
            for x in range(35, 290, 48):
                self.fill(x, 138, 14, 13, mat.SPARK)
                self.fill(x, 58, 16, 26, SAND)
        elif scene == 9:
            rect(self.rock, 0, 17, 29, 2)
            rect(self.rock, 35, 17, 29, 2)
            self.fill(10, 45, 118, 34, mat.FLOAT)
            self.fill(194, 98, 114, 32, SAND)
            self.fill(8, 159, 145, 20, WATER)
        elif scene == 10:
            rect(self.rock, 0, 20, 64, 2)
            rect(self.rock, 28, 8, 2, 12)
            rect(self.wood, 41, 22, 2, 14)
            self.fill(8, 76, 125, 22, WATER)
            self.fill(225, 135, 80, 40, SAND)
        elif scene == 11:
            rect(self.rock, 31, 17, 2, 19)
            self.fill(5, 143, 145, 34, WATER)
            self.fill(171, 143, 142, 34, LAVA)
        elif scene in (12, 13):
            # Keep inner dimensions identical while changing the wall itself.
            for left in (42, 202):
                wall = self.inert if scene == 12 and left == 202 else self.rock
                thickness = 7 if scene == 12 else (2 if left == 42 else 8)
                wall.update(
                    (i, j)
                    for i in range(left - thickness, left + 76 + thickness)
                    for j in range(32, 162 + thickness)
                    if i < left or i >= left + 76 or j >= 162
                )
                self.fill(left + 2, 130, 72, 30, SAND)
                depth = 73 if scene == 12 else 111
                self.fill(left + 2, 125 - depth, 72, depth, WATER)
        self.rebuild()

    def add_wall(self, rect):
        x, y, width, height = rect
        cells = {(i, j) for i in range(x, x + width) for j in range(y, y + height)}
        self.rock -= cells
        self.wood -= cells
        self.inert.update(cells)
        self.rebuild()

    def fill(self, x, y, w, h, m):
        points = np.mgrid[x : x + w : 1.08, y : y + h : 1.08].reshape(2, -1).T
        self.add(points, m)

    def rebuild(self, release=True):
        if release:
            supports = self.rock | self.inert
            for g in groups(self.wood):
                if not any(
                    y == H - 1 or any((x + a, y + b) in supports for a, b in NEIGHBORS)
                    for x, y in g
                ):
                    self.wood -= g
                    self.detach(g)
        self.statics = self.rock | self.wood | self.inert
        inert_boxes = set(mesh(self.inert))
        wanted = set(mesh(self.rock | self.wood)) | inert_boxes
        for key in self.static_boxes.keys() - wanted:
            self.space.remove(self.static_boxes.pop(key)[1])
        for key in wanted - self.static_boxes.keys():
            self.static_boxes[key] = rectangle(
                self.space, self.space.static_body, key, pm.Vec2d(0, 0)
            )
        for key, (_, shape, _, _) in self.static_boxes.items():
            shape.collision_type = 2 if key in inert_boxes else 0
        self.geometry_dirty = True
        self.fixed = [
            (*pos, 0, 0, 1, 0, a, b) for pos, _, a, b in self.static_boxes.values()
        ]
        self.colors = [
            texture(cells, stone)
            for cells, stone in [(self.rock, True), (self.wood, False)]
            if cells
        ]

        if self.inert:
            x, y = np.array(list(self.inert)).T
            stripe = ((x + y) % 8 < 3)[:, None]
            self.colors.insert(
                0, ((x, y), np.where(stripe, [63, 118, 129], [100, 177, 181]))
            )

    def cut(self, point, r, blast=False, wood_only=False, chisel=False, corrode=False):
        point = pm.Vec2d(*point)
        energy = 48 if blast else 12 if chisel else 0
        if not wood_only and not chisel and not corrode:
            d = self.p[:, :2] - point
            dist = np.linalg.norm(d, axis=1)
            if blast:
                self.p[:, 2:4] += (
                    d
                    / np.maximum(dist[:, None], 0.1)
                    * np.maximum(0, 115 - dist[:, None] * 38 / r)
                )
            else:
                self.p = self.p[dist > r]
        for body, piece in list(self.moving.items()):
            if wood_only and piece.stone:
                continue
            d = body.position - point
            if blast and d.length < 4 * r:
                body.apply_impulse_at_world_point(
                    d.normalized() * max(0, 70 - d.length * 18 / r) * body.mass, point
                )
            local = body.world_to_local(point) + piece.origin
            self.damage_body(body, local, r, energy)
        changed = False
        if self.inert and not (blast or wood_only or chisel or corrode):
            hit = {
                k
                for k in self.inert
                if (k[0] + 0.5 - point.x) ** 2 + (k[1] + 0.5 - point.y) ** 2 <= r * r
            }
            self.inert -= hit
            changed = bool(hit)
        for cells, stone in [(self.wood, False), (self.rock, True)]:
            if not cells or (wood_only and stone):
                continue
            if energy:
                hit = self.break_patch(cells, point, r, stone, energy)
            else:
                hit = {
                    k
                    for k in cells
                    if (k[0] + 0.5 - point.x) ** 2 + (k[1] + 0.5 - point.y) ** 2
                    <= r * r
                }
            if hit:
                if stone:
                    # Retain hand-painted floating platforms. Release islands severed
                    # from terrain that previously reached a world boundary.
                    def anchored(group):
                        return any(x in (0, W - 1) or y in (0, H - 1) for x, y in group)

                    for original in groups(cells):
                        if original.isdisjoint(hit) or not anchored(original):
                            continue
                        for g in groups(original - hit):
                            if not anchored(g):
                                self.detach(g, True)
                                cells -= g
                cells -= hit
                changed = True
        if changed:
            self.rebuild()

    def combustion(self):
        # Sample every 0.2 s. Accumulate exposure in 4-pixel patches and
        # erode at most one hot spot per sample to bound geometry rebuilds.
        kind = self.p[:, 4]
        hot = (kind == FIRE) | (kind == LAVA) | (kind == BURNING)
        self.heat[:] = np.maximum(0.0, self.heat - 0.08)
        if not hot.any():
            return
        xy = self.p[hot, :2].astype(int) // 4
        mask = np.zeros_like(self.heat, dtype=bool)
        mask[tuple(xy.T)] = True
        self.heat[mask] = np.minimum(1.5, self.heat[mask] + 0.20)
        water = self.p[kind == WATER, :2].astype(int) // 4
        self.heat[tuple(water.T)] = 0
        # Fuel burns in place and feeds a smaller number of rising flames.
        fuel = self.p[kind == BURNING, :2]
        if len(fuel):
            emit = self.rng.choice(fuel, min(24, 1 + len(fuel) // 12), replace=False)
            self.add(emit - [0, 1.2], FIRE)
        if not self.wood and not self.moving:
            return
        # Select exposed wood by its location in the heat grid. This also
        # catches beams whose surface lies exactly on a grid boundary.
        if self.heat.max() < 1.0:
            return
        candidates = []
        if self.wood:
            x, y = self.colors[-1][0]
            for dx, dy in ((0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)):
                hot = (
                    self.heat[
                        (x + dx).clip(0, W - 1) // 4, (y + dy).clip(0, H - 1) // 4
                    ]
                    >= 1.0
                )
                if hot.any():
                    i = self.rng.choice(np.flatnonzero(hot))
                    candidates.append((x[i] + 0.5, y[i] + 0.5))
        for body, piece in self.moving.items():
            if piece.stone:
                continue
            for offset, _, _, _ in piece.boxes:
                q = body.local_to_world(offset)
                if (
                    0 <= q.x < W
                    and 0 <= q.y < H
                    and self.heat[int(q.x) // 4, int(q.y) // 4] >= 1.0
                ):
                    candidates.append(q)
                    break
        if candidates:
            point = pm.Vec2d(*candidates[self.rng.integers(len(candidates))])
            a, b = int(point.x) // 4, int(point.y) // 4
            self.heat[max(0, a - 1) : a + 2, max(0, b - 1) : b + 2] = 0
            self.cut(point, 2.2, wood_only=True)
            self.add([point + (dx, dy) for dx in (-1, 0, 1) for dy in (-1, 0, 1)], FIRE)

    def alchemy(self, boxes):
        s = self.solver
        s.react(self.p, boxes, self.frame // 4)
        kind = self.p[:, 4]
        lit = np.flatnonzero((kind == mat.SPARK) & (self.p[:, 7] > 0))
        if len(lit):
            point = self.p[lit[0], :2].copy()
            dist = np.linalg.norm(self.p[:, :2] - point, axis=1)
            powder = kind == mat.SPARK
            burn = powder & (dist < 12)
            self.p[powder & (dist < 18), 7] = 1.0
            self.p[burn, 4] = FIRE
            self.p[burn, 5] = self.rng.uniform(0.6, 1.5, burn.sum())
            self.p[burn, 7] = 0.0
            if burn.sum() >= 8:
                self.cut(point, min(13, 3 + burn.sum() ** 0.5), blast=True)
        # Consume etchant at solid surfaces in small bites, leaving the other
        # particles untouched. Use the collision mesh for moving surfaces too.
        if self.frame % 12 == 0:
            ids = np.flatnonzero(kind == mat.ETCH)
            if len(ids):
                for i in self.rng.choice(ids, min(len(ids), 48), replace=False):
                    q = tuple(self.p[i, :2])
                    hit = self.space.point_query_nearest(q, 1.4, pm.ShapeFilter())
                    if (
                        hit is None
                        or isinstance(hit.shape, pm.Segment)
                        or hit.shape.collision_type == 2
                    ):
                        continue
                    contact = hit.point
                    spent = (kind == mat.ETCH) & (
                        np.linalg.norm(self.p[:, :2] - contact, axis=1) < 4
                    )
                    self.p[spent, 4] = SMOKE
                    self.p[spent, 5] = 6.0
                    self.cut(contact, 3, corrode=True)
                    break

    def tick(self):
        self.space.gravity = (0, self.params[0])
        self.frame += 1
        if len(self.p):
            boxes = self.collision_boxes()
            impulse = np.zeros((len(boxes), 2), np.float32)
            s = self.solver
            s.advance(self.p, boxes, impulse, *self.params)
            self.overflow = bool(s.overflow[None])
            self.transfer_impulses(boxes, impulse)
            if self.frame % 4 == 0 and (self.p[:, 4] >= mat.ORE).any():
                self.alchemy(boxes)
            expired = (self.p[:, 4] == SMOKE) & (self.p[:, 5] <= 0)
            if expired.any():
                self.p = self.p[~expired]
        if self.frame % 12 == 0:
            self.combustion()
        self.step_bodies()
