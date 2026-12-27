import taichi as ti
from materials import ORE, GOLD, SPORE, FROST, FLOAT, SPARK, ELIXIR, GEL, ETCH
from materials import WATER, SAND, OIL, FIRE, SMOKE, STEAM, GAS, LAVA, SNOW, BURNING


@ti.func
def airborne(m):
    return FIRE <= m <= GAS


@ti.func
def granular(m):
    return m == SAND or m == SNOW or ORE <= m <= SPARK


@ti.func
def grain_mass(m):
    # Liquid pressure and impulses on rigid surfaces must use the same mass.
    return 0.58 if m == SNOW else (5.0 if m == GOLD else 2.5)


W, H, TILE = 320, 180, 5
LIMIT, CAP = 60000, 192
DT = 1 / 180
V = ti.math.vec2
arr = ti.types.ndarray(dtype=ti.f32, ndim=2)


@ti.data_oriented
class Solver:
    def __init__(self, size=(W, H), vent_smoke=False):
        self.width, self.height = size
        self.vent_smoke = vent_smoke
        shape = (self.width // 2 + 2, self.height // 2 + 2)
        self.count = ti.field(int, shape)
        self.ids = ti.field(int, (*shape, CAP))
        self.rho = ti.field(float, LIMIT)
        self.dv = ti.Vector.field(2, float, LIMIT)
        shape = (self.width // TILE + 2, self.height // TILE + 2)
        self.blocks = ti.field(int, shape)
        self.tiles = ti.field(int, (*shape, 40))
        self.overflow = ti.field(int, ())
        self.product = ti.field(int, LIMIT)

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
            if (c >= 0).all() and (
                c < V(self.width // TILE + 2, self.height // TILE + 2)
            ).all():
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
                    if not airborne(p[j, 4]):
                        # Reduce available pore volume for water inside packed sand.
                        volume = 1.45 if p[i, 4] == WATER and p[j, 4] == SAND else 1.0
                        rho += (
                            volume
                            * ti.max(0.0, 1.0 - (x - self.pos(p, j)).norm() / 2) ** 2
                        )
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
            heat, wet, fuel = 0.0, False, False
            if airborne(m):
                # Buoyancy, eddies and pressure let gases pool and flow along roofs.
                rise = 32.0
                if m == STEAM:
                    rise = 51.0
                elif m == GAS:
                    rise = 18.0
                elif m == FIRE:
                    rise = 40.0
                drift = 14 * ti.sin(x.y * 0.19 + p[i, 5] * 3 + i * 0.37)
                acc = V(wind * 1.6 + drift, -rise) - v * 2.3
            elif m == FLOAT:
                acc = V(wind * 0.25, -gravity * 0.75) - v * 1.8
            elif m == GEL:
                acc -= v * 5.0
            elif m == LAVA:
                acc -= v * 3.0
            elif m == SNOW:
                acc -= v * 2.0
            elif m == SAND:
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
                        if other == FIRE or other == BURNING or other == LAVA:
                            heat = ti.max(heat, 2.5 if other == LAVA else 1.0)
                        wet = wet or other == WATER or other == SNOW
                        fuel = fuel or other == OIL or other == GAS
                        if airborne(m):
                            if airborne(other):
                                acc += n * 75.0 * (2.0 - r)
                            elif other == WATER or other == SAND:
                                acc += n * 45.0 * (2.0 - r)
                        elif not airborne(other):
                            rel = self.vel(p, j) - v
                            w = 1 - r * 0.5
                            if (m == SAND and other == WATER) or (
                                m == WATER and other == SAND
                            ):
                                # Water represents a volume of fluid, not a hard bead.
                                # Use the fluid pressure only, with a small soft core
                                # so water can drain through gaps in a packed bed.
                                liquid = i if m == WATER else j
                                pore_pressure = pressure * ti.max(
                                    0.0, self.rho[liquid] - 2.425
                                )
                                drag = ti.min(14.0, visc) * w
                                force = (
                                    n
                                    * (
                                        0.72 * pore_pressure * w
                                        + 1800.0 * ti.max(0.0, 0.58 - r)
                                    )
                                    + drag * rel
                                )
                                acc += force if m == WATER else force / 2.5
                            elif granular(m) and granular(other):
                                if r < 1.08:
                                    normal = rel.dot(n)
                                    load = ti.max(0.0, 18000 * (1.08 - r) + 32 * normal)
                                    tangent = rel - normal * n
                                    acc += load * n + tangent * ti.min(
                                        27.0, friction * load / (tangent.norm() + 0.01)
                                    )
                                elif r < 1.6:
                                    acc -= n * (
                                        cohesion
                                        + (34.0 if m == SNOW and other == SNOW else 0.0)
                                    )
                            else:
                                # Compact density kernel with a short-range contact core.
                                f = pressure * ti.max(
                                    0.0, self.rho[i] + self.rho[j] - 4.85
                                )
                                mass = 1.0
                                if granular(m):
                                    mass = grain_mass(m)
                                elif m == LAVA:
                                    mass = 2.1
                                elif m == OIL or m == BURNING:
                                    mass = 0.68
                                acc += (
                                    n * (f * w + 5000 * ti.max(0.0, 0.87 - r))
                                    + (
                                        visc
                                        + (
                                            18.0
                                            if m == LAVA
                                            or other == LAVA
                                            or m == GEL
                                            or other == GEL
                                            else 0.0
                                        )
                                    )
                                    * w
                                    * rel
                                ) / mass
            if not airborne(m):
                acc.x += wind * ti.max(0.0, 2.2 - self.rho[i])
            if m == FIRE and fuel:
                acc += V(0.0, 44.0) - v * 12.0
            self.dv[i] = acc * DT
            # Write only this particle's thermal state. Material changes wait for
            # the next pass so ignition cannot ripple through a cloud in one step.
            exposure = p[i, 7]
            if m == FIRE or m == BURNING or m == LAVA:
                exposure = ti.max(0.0, exposure + DT * (1.0 if wet else -0.25))
            elif (
                m == OIL
                or m == WATER
                or m == SNOW
                or m == GAS
                or (m == SAND and p[i, 6] == 1)
            ):
                exposure = ti.max(0.0, exposure + DT * (heat if heat > 0 else -0.14))
            p[i, 7] = exposure

    @ti.func
    def move(self, p: arr, boxes: arr, impulses: arr, friction: float):
        for i in range(p.shape[0]):
            m = p[i, 4]
            life = p[i, 5]
            exposure = p[i, 7]
            if m == FIRE or m == SMOKE or m == STEAM or m == BURNING:
                life -= DT
            if m == FIRE and (life <= 0 or exposure > 0.12):
                m, life = SMOKE, 24.0 + i % 14
            elif m == STEAM and life <= 0:
                m, life = WATER, 0.0
            elif m == GAS and exposure > 0.14:
                m, life = FIRE, 1.6 + (i % 9) * 0.1
            elif m == WATER and exposure > 0.75:
                m, life = STEAM, 9.0 + i % 7
            elif m == SNOW and exposure > 0.24:
                m, life = WATER, 0.0
            elif m == OIL and exposure > 0.30:
                m, life = BURNING, 3.0 + (i % 21) * 0.1
            elif m == BURNING:
                if exposure > 0.55:
                    m, life = OIL, 0.0
                elif life <= 0:
                    m, life = SMOKE, 24.0 + i % 14
            elif m == LAVA and exposure > 0.65:
                m, life = SAND, (i % 7) * 0.01
                p[i, 6] = 2
            elif m == SAND and p[i, 6] == 1 and exposure > 0.85:
                m, life = FIRE, 2.0
                p[i, 6] = 0
            if m != p[i, 4]:
                p[i, 7] = 0.0
            p[i, 4], p[i, 5] = m, life
            # Identical wall distances let grains stack in perfectly straight columns.
            radius = 0.51
            if granular(m):
                radius += p[i, 5]
            v = self.vel(p, i) + self.dv[i]
            v *= ti.min(1.0, 125.0 / (v.norm() + 0.001))
            x = self.pos(p, i) + v * DT
            base = ti.cast(
                ti.math.clamp(x, V(0), V(self.width - 1, self.height - 1)) / TILE, int
            )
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
                        if granular(m):
                            tan = rel + delta
                            delta -= tan * ti.min(
                                1.0, friction * speed / (tan.norm() + 0.001)
                            )
                        v += delta
                        scale = 1.0
                        if granular(m):
                            scale = grain_mass(m)
                        elif airborne(m):
                            scale = 0.01
                        for axis in ti.static(range(2)):
                            ti.atomic_add(impulses[j, axis], -delta[axis] * scale)
            for axis in ti.static(range(2)):
                end = ti.static((self.width, self.height)[axis]) - radius
                if x[axis] < radius or x[axis] > end:
                    if ti.static(self.vent_smoke):
                        if m == SMOKE:
                            p[i, 5] = 0.0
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

    @ti.kernel
    def react(self, p: arr, boxes: arr, cycle: int):
        # One synchronous reaction generation per pass. A catalyst or flame
        # can affect immediate neighbors only, even in a densely packed tank.
        self.index(p, boxes)
        for i in range(p.shape[0]):
            m = ti.cast(p[i, 4], int)
            x = self.pos(p, i)
            neighbors = 0
            for a, b in ti.ndrange(3, 3):
                c = ti.cast(x / 2, int) + ti.Vector([a, b])
                for k in range(ti.min(CAP, self.count[c])):
                    j = self.ids[c, k]
                    if i != j and (x - self.pos(p, j)).norm_sqr() < 3.61:
                        neighbors |= 1 << ti.cast(p[j, 4], int)
            hot = (neighbors & ((1 << FIRE) | (1 << LAVA) | (1 << BURNING))) != 0
            nxt = m
            if m == SAND and p[i, 6] == 0 and neighbors & (1 << ELIXIR):
                nxt = ORE
            elif m == ORE and hot:
                nxt = GOLD
            elif m == WATER:
                if neighbors & (1 << FROST):
                    nxt = SNOW
                elif neighbors & ((1 << SPORE) | (1 << GEL)) and (i + cycle) % 3 == 0:
                    nxt = GEL
            elif m == SPORE and neighbors & (1 << WATER):
                nxt = GEL
            elif m == GEL and hot:
                nxt = GAS
            elif m == FLOAT and neighbors & (1 << WATER):
                nxt = SAND
            elif m == FROST and hot:
                nxt = WATER
            elif m == LAVA and neighbors & (1 << FROST):
                nxt = SAND
            elif m == ETCH and neighbors & (1 << WATER):
                nxt = WATER
            elif m == SPARK:
                if neighbors & (1 << WATER):
                    nxt = SAND
                elif hot:
                    # Latch ignition for the rigid-body explosion pass.
                    p[i, 7] = 1.0
            self.product[i] = nxt
        for i in range(p.shape[0]):
            m = self.product[i]
            if m != p[i, 4]:
                p[i, 6] = 2.0 if p[i, 4] == LAVA else 0.0
                p[i, 4] = m
                p[i, 5] = 0.01 * (i % 7) if granular(m) else 0.0
                p[i, 7] = 0.0
