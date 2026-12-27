"""Launch the infinite mine independently of the material editor."""

import argparse
import os
import tempfile
import time
from pathlib import Path
import numpy as np
import pygame as pg
from main import init, PhysicsClock
from mine import Mine, V, START, VIEW, WOOD, WATER, generate, region, CW, CH, W, H, HOME
from mine_art import Painter
from materials import SMOKE
from mine import ROCK
from level_lab import empty


def check_smoke(g):
    # Clear a shaft through the old world-space ceiling at y=0.
    g.saved = {}
    g.source = lambda key: (np.zeros((CW, CH), np.uint8), empty())
    g.shift((100, 100))
    g.frozen.clear()
    g.saved.clear()
    g.shift(HOME)
    g.pos = V(START)
    g.camera = g.pos - (0, 13)
    g.vel = V()
    g.flight = True
    g.cells[80:115, 18:21] = WOOD
    g.remesh()
    p = np.zeros((14, 8), np.float32)
    p[:, 4:6] = (SMOKE, 30)
    p[:12, 0] = np.arange(12) * 3 + 205
    p[:12, 1] = 12 - g.origin[1]
    p[12, :2] = (97, 22)
    p[13, :2] = (140, 0.6)
    p[:, 3] = -14
    g.p = p
    for _ in range(90):
        g.tick_game()
    assert len(g.p) == 13  # only the distant edge vents
    assert 21 <= g.p[12, 1] < 24
    assert (g.p[:12, 1] + g.origin[1] < -3).all()
    for _ in range(165):
        g.tick_game(lift=True)
    assert g.origin[1] < HOME[1] * CH and len(g.p) == 13
    assert (g.p[:12, 1] + g.origin[1] < -35).all()
    print(
        "Smoke rose across the old ceiling and survived upward streaming. Real roof retained smoke."
    )


def check_beam(g):
    # Suspend a beam over a floor. Its support crosses a chunk seam.
    g.shift(HOME)
    g.cells.fill(0)
    g.p = empty()
    g.pos = V(START)
    g.camera = g.pos - (0, 13)
    g.vel = V()
    g.flight = True
    g.cells[:, 225:230] = ROCK
    g.cells[245:260, 130:143] = ROCK
    g.cells[250:253, 143:185] = WOOD
    g.cells[245:295, 185:189] = WOOD
    g.remesh()
    g.blast(V(251, 163) + g.origin)

    def beam():
        return max(g.moving, key=lambda b: len(g.moving[b].cells))

    body = beam()
    assert len(g.moving[body].cells) >= 200
    body.angular_velocity = 0.35
    for _ in range(15):
        g.tick_game()
    assert body.position.y > 185 and body.velocity.y > 0 and body.angle > 0

    def state(b):
        return (
            *[v + o for v, o in zip(b.position, g.origin)],
            b.angle,
            *b.velocity,
            b.angular_velocity,
        )

    before = state(body)
    g.shift((0, -2))
    assert np.allclose(state(body), before)
    g.shift((90, 50))
    assert not g.moving
    g.shift(HOME)
    assert np.allclose(state(beam()), before)
    for _ in range(100):
        g.tick_game()
    body = beam()
    assert 205 < body.position.y < 225 and len(g.moving[body].cells) >= 200
    painter = Painter(g)
    painter.render(g, g.pos + V(20, 0))
    piece = g.moving[body]
    plank = body.local_to_world((270.5, 187.5) - piece.origin)
    screen = V(plank) + g.origin - g.viewport()
    assert painter.inspect(int(screen.x), int(screen.y)) == "Timber"
    g.pos = V(body.position) + g.origin - V(0, 20)
    g.flight = False
    for _ in range(55):
        g.tick_game()
    assert g.grounded and g.pos.y - g.origin[1] < 224
    g.shoot(V(body.position) + g.origin + V(0, 12))
    assert body not in g.moving and len(g.moving[beam()].cells) > 30
    print(
        "Beam release, rotation, streaming, landing, inspection, walking and fracture passed."
    )


def check(solver, root):
    # Compare the same area sampled continuously and streamed in small pieces.
    for seed, left, top in [(37, -80, -60), (112, -520, 220)]:
        terrain, fill = region(seed, left, top, 5 * CW, 4 * CH)
        for x in range(0, 5 * CW, CW):
            for y in range(0, 4 * CH, CH):
                cells, matter = region(seed, left + x, top + y, CW, CH)
                sl = np.s_[x : x + CW, y : y + CH]
                assert np.array_equal(cells, terrain[sl])
                assert np.array_equal(matter, fill[sl])
    print("Continuous terrain and material seams passed.")
    g = Mine(solver, 37, root)
    painter = Painter(g)
    painter.render(g, V(220, 81))
    ox, oy = g.viewport()
    for x, y, name in [
        (210, 89, "Timber"),
        (218, 80, "Water"),
        (99, 64, "Sand"),
        (144, 87, "Miner"),
        (144, 96, "Stone"),
        (144, 77, "Air"),
    ]:
        assert painter.inspect(x - ox, y - oy) == name, name
    assert not g.solid(g.pos) and g.cells[210 - g.origin[0], 89 - g.origin[1]] == WOOD
    for _ in range(16):
        g.tick_game(1)
    assert g.pos.x > 153 and g.grounded
    for _ in range(28):
        g.tick_game(lift=True)
    assert g.pos.y < 80 and not g.solid(g.pos)
    for _ in range(54):
        g.tick_game(down=True)
    assert g.grounded and not g.solid(g.pos)
    # Walk across the deck and stop at the reservoir.
    for _ in range(95):
        g.tick_game(1)
    assert 202 < g.pos.x < 208, g.pos
    g.pos = V(START)
    g.vel = V()
    g.shoot(V(220, 81))
    assert not g.cells[208 - g.origin[0], 84 - g.origin[1]]
    for _ in range(120):
        g.tick_game()
    water = g.p[g.p[:, 4] == WATER, :2] + g.origin
    spill = water[(water[:, 0] < 208) & (water[:, 0] > 162) & (water[:, 1] > 70)]
    painter.render(g, V(220, 81))
    ox, oy = g.viewport()
    assert any(
        painter.inspect(x - ox, y - oy) == "Water"
        for x, y in spill[:, :2].astype(int)
        if 0 <= x - ox < VIEW[0] and 0 <= y - oy < VIEW[1]
    )
    print("Material inspection including moving water passed.")
    assert np.isfinite(g.p).all()
    before = g.cells.copy()
    counts = np.bincount(g.p[:, 4].astype(int))
    for key in [(1, 0), (5, -9), (-22, 500), (-5, -9), HOME]:
        assert g.shift(key)
    assert np.array_equal(g.cells, before)
    assert np.array_equal(counts, np.bincount(g.p[:, 4].astype(int)))
    assert len(g.active) == (W // CW) * (H // CH)
    print("Walk, collision, flight, reservoir breach and streamed restoration passed.")
    # Fly through multiple seams in both axes, drilling through obstructions.
    for direction in (V(1, 0), V(0, -1), V(-1, 0), V(0, 1)):
        for _ in range(195):
            goal = g.pos + direction * 44
            g.tick_game(fly=goal, aim=goal)
            assert not g.solid(g.pos)
            assert np.isfinite(g.p).all()
            x, y = g.viewport()
            assert (
                40 <= x - g.origin[0] <= W - VIEW[0] - 40
                and 90 <= y - g.origin[1] <= H - VIEW[1] - 90
            )
        print("Travel", direction, "position", g.pos, "window", g.origin)
    for k in [(-541, 234), (14003, -900)]:
        a, p = generate(37, k)
        b, q = generate(37, k)
        assert np.array_equal(a, b) and np.array_equal(p, q)
    print("Travel and reproducible generation passed.")
    check_smoke(g)
    check_beam(g)


def play(solver, root, seed, test):
    if test:
        os.environ["SDL_VIDEODRIVER"] = "dummy"
    pg.display.init()
    pg.font.init()
    scale = max(
        3,
        min(
            6,
            (pg.display.Info().current_w - 32) // VIEW[0],
            (pg.display.Info().current_h - 120) // VIEW[1],
        ),
    )
    if test:
        scale = 6
    width, height = VIEW[0] * scale, VIEW[1] * scale
    screen = pg.display.set_mode((width, height + 68))
    viewport = screen.subsurface((0, 0, width, height))
    pg.display.set_caption("Strata   /   The Sump")
    pg.mouse.set_visible(False)
    font = pg.font.SysFont("segoeui", 16 if width >= 900 else 13)
    bold = pg.font.SysFont("segoeui", 19 if width >= 900 else 14, bold=True)
    game = Mine(solver, seed, root)
    painter = Painter(game)
    clock = pg.time.Clock()
    timer = PhysicsClock()
    paused = False
    stride = 101 if width >= 900 else 78
    buttons = [
        pg.Rect(width - 10 - (3 - i) * stride, height + 14, stride - 7, 39)
        for i in range(3)
    ]
    target = V(210, 78)
    last = time.perf_counter()
    frame = 0
    queued = None

    def label(msg, x, y, color="#d5e4e7", strong=False):
        screen.blit((bold if strong else font).render(msg, True, color), (x, y))

    while True:
        now = time.perf_counter()
        elapsed = now - last
        last = now
        for e in pg.event.get():
            if e.type == pg.QUIT or (e.type == pg.KEYDOWN and e.key == pg.K_ESCAPE):
                pg.quit()
                return
            if e.type == pg.KEYDOWN and e.key == pg.K_f:
                game.flight = not game.flight
            if e.type == pg.KEYDOWN and e.key == pg.K_p:
                paused = not paused
            if e.type == pg.MOUSEBUTTONDOWN and e.button == 1:
                if e.pos[1] < height and not paused:
                    queued = V(game.viewport()) + V(e.pos) / scale
                if buttons[0].collidepoint(e.pos):
                    game.flight = not game.flight
                if buttons[1].collidepoint(e.pos):
                    if game.shift(HOME):
                        game.pos = V(START)
                        game.camera = game.pos - (0, 13)
                        game.vel = V()
                if buttons[2].collidepoint(e.pos):
                    paused = not paused
        mx, my = pg.mouse.get_pos()
        inside = 0 <= mx < width and 0 <= my < height and pg.mouse.get_focused()
        if test:
            mx, my = 175 * scale, 59 * scale
            inside = True
        if inside:
            target = V(game.viewport()) + V(mx, my) / scale
        keys = pg.key.get_pressed()
        mouse = pg.mouse.get_pressed()
        axis = int(keys[pg.K_d] or keys[pg.K_RIGHT]) - int(
            keys[pg.K_a] or keys[pg.K_LEFT]
        )
        lift = bool(keys[pg.K_w] or keys[pg.K_SPACE] or keys[pg.K_UP])
        down = bool(keys[pg.K_s] or keys[pg.K_DOWN])
        for _ in range(1 if test else timer.due(elapsed, paused)):
            aim = (
                queued
                if queued is not None
                else target
                if mouse[0] and inside
                else None
            )
            if test:
                target = V(210, 78)
                aim = target if frame == 76 else None
            game.tick_game(
                axis, lift, down, target if mouse[2] and inside else None, aim
            )
            queued = None
        pg.transform.scale(painter.render(game, target), (width, height), viewport)
        if inside:
            for d in (-1, 1):
                pg.draw.line(screen, "#fff8ce", (mx + 4 * d, my), (mx + 10 * d, my), 2)
                pg.draw.line(screen, "#fff8ce", (mx, my + 4 * d), (mx, my + 10 * d), 2)
        pg.mouse.set_visible(not inside)
        pg.draw.rect(screen, "#0e1620", (0, height, width, 68))
        label("THE SUMP", 16, height + 7, "#ffcd7e", True)
        label(
            f"X {round(game.pos.x - START[0])}   Y {round(game.pos.y - START[1])}   {clock.get_fps():.0f} fps"
            if width >= 768
            else f"{clock.get_fps():.0f} fps",
            128 if width >= 900 else 96,
            height + 10,
            "#93b3bd",
        )
        if inside:
            px, py = mx // scale, my // scale
            sample = buttons[0].left - (177 if width >= 900 else 124)
            pg.draw.rect(
                screen, painter.canvas.get_at((px, py)), (sample, height + 14, 13, 13)
            )
            pg.draw.rect(screen, "#8ba7ad", (sample, height + 14, 13, 13), 1)
            label(painter.inspect(px, py), sample + 21, height + 7, "#ffda99", True)
        hint = "A / D   Walk      W / S   Rise / descend      Right drag   Fly      Left click   Blast"
        if width < 900:
            hint = "A/D walk    W/S fly    Right fly    Left blast"
        if paused:
            hint = "Paused"
        if game.blocked or game.overflow:
            hint = "Simulation capacity reached"
        label(hint, 16, height + 36)
        for i, title in enumerate(
            [
                "Hover on" if game.flight else "Hover off",
                "Home",
                "Play" if paused else "Pause",
            ]
        ):
            pg.draw.rect(
                screen,
                "#28504f"
                if (i == 0 and game.flight) or buttons[i].collidepoint((mx, my))
                else "#1f3040",
                buttons[i],
                border_radius=5,
            )
            text = font.render(title, True, "#c8eee7")
            screen.blit(text, text.get_rect(center=buttons[i].center))
        pg.display.flip()
        frame += 1
        if test and frame in (70, 84, 145):
            Path(".cache").mkdir(exist_ok=True)
            pg.image.save(screen, f".cache/mine-{frame}.png")
            if frame == 145:
                print("Render test complete", len(game.p), "particles")
                pg.quit()
                return
        clock.tick(0 if test else 60)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--seed", type=int, default=37)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--test", action="store_true")
    parser.add_argument("--cpu", action="store_true")
    args = parser.parse_args()
    solver = init(args.cpu, size=(W, H), vent_smoke=True)
    with tempfile.TemporaryDirectory(prefix="strata-mine-") as directory:
        if args.check:
            check(solver, directory)
        else:
            play(solver, directory, args.seed, args.test)
