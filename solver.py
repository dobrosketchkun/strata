import taichi as ti

W, H, TILE = 320, 180, 5
LIMIT, CAP = 60000, 48
DT = 1 / 180
V = ti.math.vec2
arr = ti.types.ndarray(dtype=ti.f32, ndim=2)


@ti.data_oriented
class Solver:
    def __init__(self):
        shape = (W // 2 + 2, H // 2 + 2)
        self.count = ti.field(int, shape)
        self.ids = ti.field(int, (*shape, CAP))
        self.rho = ti.field(float, LIMIT)
        self.dv = ti.Vector.field(2, float, LIMIT)
        shape = (W // TILE + 2, H // TILE + 2)
        self.blocks = ti.field(int, shape)
        self.tiles = ti.field(int, (*shape, 40))
        self.overflow = ti.field(int, ())

    @ti.func
    def pos(self, p: ti.template(), i):
        return V(p[i, 0], p[i, 1])

    @ti.func
    def vel(self, p: ti.template(), i):
        return V(p[i, 2], p[i, 3])

    @ti.func
    def index(self, p: arr, boxes: arr):
        self.overflow[None] = 0
        for c in ti.grouped(self.count):
            self.count[c] = 0
        for c in ti.grouped(self.blocks):
            self.blocks[c] = 0
        for j in range(boxes.shape[0]):
            c = ti.cast(ti.floor(self.pos(boxes, j) / TILE), int) + 1
            if (c >= 0).all() and (c < V(W // TILE + 2, H // TILE + 2)).all():
                slot = ti.atomic_add(self.blocks[c], 1)
                if slot < 40:
                    self.tiles[c, slot] = j
                else:
                    self.overflow[None] = 1
        for i in range(p.shape[0]):
            c = ti.cast(self.pos(p, i) / 2, int) + 1
            slot = ti.atomic_add(self.count[c], 1)
            if slot < CAP:
                self.ids[c, slot] = i
            else:
                self.overflow[None] = 1

    @ti.func
    def density(self, p: arr):
        for i in range(p.shape[0]):
            x = self.pos(p, i)
            rho = 0.0
            for a, b in ti.ndrange(3, 3):
                c = ti.cast(x / 2, int) + ti.Vector([a, b])
                for k in range(ti.min(CAP, self.count[c])):
                    j = self.ids[c, k]
                    if p[j, 4] < 3:
                        rho += ti.max(0.0, 1.0 - (x - self.pos(p, j)).norm() / 2) ** 2
            self.rho[i] = rho

    @ti.func
    def forces(
        self,
        p: arr,
        gravity: float,
        pressure: float,
        visc: float,
        friction: float,
        cohesion: float,
        wind: float,
    ):
        for i in range(p.shape[0]):
            x, v, m = self.pos(p, i), self.vel(p, i), p[i, 4]
            acc = V(0, gravity)
            hot, wet = False, False
            if m >= 3:
                acc = V(wind * 3, -55) - v * 1.8
            elif m == 1:
                acc -= v * 0.75
            for a, b in ti.ndrange(3, 3):
                c = ti.cast(x / 2, int) + ti.Vector([a, b])
                for k in range(ti.min(CAP, self.count[c])):
                    j = self.ids[c, k]
                    d = x - self.pos(p, j)
                    if i != j and d.norm_sqr() < 4:
                        r = d.norm(1e-8)
                        n = d / r
                        other = p[j, 4]
                        hot = hot or other == 3
                        wet = wet or other == 0
                        if m < 3 and other < 3:
                            rel = self.vel(p, j) - v
                            w = 1 - r * 0.5
                            if m == 1 and other == 1:
                                if r < 1.08:
                                    normal = rel.dot(n)
                                    load = ti.max(0.0, 18000 * (1.08 - r) + 32 * normal)
                                    tangent = rel - normal * n
                                    acc += load * n + tangent * ti.min(
                                        27.0, friction * load / (tangent.norm() + 0.01)
                                    )
                                elif r < 1.6:
                                    acc -= n * cohesion
                            else:
                                # Compact density kernel with a short-range contact core.
                                f = pressure * ti.max(
                                    0.0, self.rho[i] + self.rho[j] - 4.85
                                )
                                mass = 1.0
                                if m == 1:
                                    mass = 2.5
                                elif m == 2:
                                    mass = 0.68
                                acc += (
                                    n * (f * w + 5000 * ti.max(0.0, 0.87 - r))
                                    + visc * w * rel
                                ) / mass
            if m < 3:
                acc.x += wind * ti.max(0.0, 2.2 - self.rho[i])
            # Grain friction acts on relative velocity only so a clump can fall freely.
            self.dv[i] = acc * DT
            if (m == 2 and hot) or (m == 0 and hot) or (m == 3 and wet):
                p[i, 5] = -1

    @ti.func
    def move(self, p: arr, boxes: arr, impulses: arr, friction: float):
        for i in range(p.shape[0]):
            m = p[i, 4]
            if p[i, 5] < 0:
                p[i, 4] = 4
                if m == 2:
                    p[i, 4] = 3
                p[i, 5] = 1.4
            if p[i, 4] == 3 and 0 < p[i, 5] < 0.45:
                p[i, 4] = 4
            if p[i, 4] >= 3:
                p[i, 5] -= DT
                if p[i, 5] <= 0:
                    p[i, 5] = 0
            # Identical wall distances let grains stack in perfectly straight columns.
            radius = 0.51
            if m == 1:
                radius += p[i, 5]
            v = self.vel(p, i) + self.dv[i]
            v *= ti.min(1.0, 125.0 / (v.norm() + 0.001))
            x = self.pos(p, i) + v * DT
            base = ti.cast(ti.math.clamp(x, V(0), V(W - 1, H - 1)) / TILE, int)
            for a, b in ti.ndrange(3, 3):
                c = base + ti.Vector([a, b])
                for k in range(ti.min(40, self.blocks[c])):
                    j = self.tiles[c, k]
                    d = x - self.pos(boxes, j)
                    u = V(boxes[j, 4], boxes[j, 5])
                    t = V(-u.y, u.x)
                    q = V(d.dot(u), d.dot(t))
                    gap = ti.abs(q) - V(boxes[j, 6], boxes[j, 7])
                    if ti.max(gap.x, gap.y) < radius:
                        n = u * ti.math.sign(q.x + 0.00001)
                        if gap.y > gap.x:
                            n = t * ti.math.sign(q.y + 0.00001)
                        x += n * (radius - ti.max(gap.x, gap.y))
                        rel = v - self.vel(boxes, j)
                        speed = ti.max(0.0, -rel.dot(n))
                        delta = speed * n
                        if m == 1:
                            tan = rel + delta
                            delta -= tan * ti.min(
                                1.0, friction * speed / (tan.norm() + 0.001)
                            )
                        v += delta
                        scale = 1.0
                        if m == 1:
                            scale = 2.5
                        elif m >= 3:
                            scale = 0.01
                        for axis in ti.static(range(2)):
                            ti.atomic_add(impulses[j, axis], -delta[axis] * scale)
            for axis in ti.static(range(2)):
                end = ti.static((W, H)[axis]) - radius
                if x[axis] < radius or x[axis] > end:
                    x[axis] = ti.math.clamp(x[axis], radius, end)
                    v[axis] = 0
                p[i, axis], p[i, axis + 2] = x[axis], v[axis]

    @ti.kernel
    def advance(
        self,
        p: arr,
        boxes: arr,
        impulses: arr,
        gravity: float,
        pressure: float,
        visc: float,
        friction: float,
        cohesion: float,
        wind: float,
    ):
        # Keep the arrays on device across all passes in one physics tick.
        for _ in ti.static(range(3)):
            self.index(p, boxes)
            self.density(p)
            self.forces(p, gravity, pressure, visc, friction, cohesion, wind)
            self.move(p, boxes, impulses, friction)
