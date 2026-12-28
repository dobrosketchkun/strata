use crate::{
    fluid::Kind::{self, *},
    solids::Piece,
    world::{
        Tool::{self, *},
        World,
    },
    *,
};
pub const HINTS: [&str; BRUSH.len()] = [
    "Quenches flames and cools lava. Sustained heat makes steam.",
    "Shift the wind or raise cohesion to change how grains pile up.",
    "Hold fire against the surface. Ignited oil feeds flames for several seconds.",
    "Keep the flame near fuel. Timber needs sustained heat before it chars through.",
    "Build a ceiling to trap gas. Cut a vent and watch the plume escape.",
    "Build from stone or the floor. Exposed wood burns through in small patches.",
    "Break structures and scatter particles with a radial impulse.",
    "Remove matter cleanly without creating debris.",
    "Chip stone and split wood. Right-drag works with any tool.",
    "Drifts upward and lingers for 24 to 38 seconds. Try changing the wind.",
    "Collect it under a roof. After 9 to 15 seconds it condenses and falls as water.",
    "Rises and gathers under ceilings. Light the edge of a cloud to start a flame front.",
    "Melts snow, heats fuel and boils water. Quenching it creates rocky grains.",
    "Floats on water and clumps together. Fire or lava melts it into water.",
    "Heat pink ore with fire or lava to make heavy gold grains.",
    "Dense grains sink through water. Compare them with sand.",
    "Seed water to grow a green gel. The gel spreads to nearby water.",
    "Freezes water into snow and quenches lava into stone grains.",
    "Falls upward until it touches water, then turns into ordinary sand.",
    "Light a trail with fire for a chain of blasts. Water ruins the powder.",
    "Pour onto sand to make pink ore, then heat the ore to make gold.",
    "Spreads in water. Heat releases flammable gas.",
    "Eats through wood and stone on contact. Water neutralizes it.",
    "Drag a straight horizontal or vertical wall. Only Erase can remove it.",
    "Thicker than water. Blood can quench fire and boil into steam.",
    "Clumps on impact. Heat the pieces until they char and smoke.",
    "Spreads fire and smoke. Water can put it out.",
    "Dissolves into brine on contact with water.",
    "Melts snow. Strong heat leaves salt behind.",
    "Slow amber sap. Heat it to make long-burning fuel.",
    "Mix with water to make heavy mud.",
    "Sluggish sediment. Heat it to dry it into sand.",
    "Lights dark caves. Contact with oil makes sparkpowder.",
];
pub const TOOLS: [&str; BRUSH.len()] = [
    "Water",
    "Sand",
    "Oil",
    "Fire",
    "Stone",
    "Timber",
    "Blast",
    "Erase",
    "Chisel",
    "Smoke",
    "Steam",
    "Fuel gas",
    "Lava",
    "Snow",
    "Ore",
    "Gold",
    "Spore",
    "Frost salt",
    "Sky dust",
    "Sparkpowder",
    "Elixir",
    "Gel",
    "Etchant",
    "Inert wall",
    "Blood",
    "Meat",
    "Burning oil",
    "Salt",
    "Brine",
    "Resin",
    "Ash",
    "Mud",
    "Sun dust",
];
pub const PAGES: [[usize; 12]; 3] = [
    [0, 1, 2, 3, 4, 5, 13, 12, 11, 10, 9, 23],
    [20, 14, 15, 16, 21, 22, 17, 18, 19, 0, 3, 23],
    [27, 28, 29, 30, 31, 32, 24, 25, 26, 0, 2, 3],
];
pub const FIELD_TOOLS: [usize; BRUSH.len()] = [
    0, 1, 2, 3, 4, 5, 9, 10, 11, 12, 13, 26, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 27,
    28, 29, 30, 31, 32, 6, 8, 7,
];
pub fn tool_page(k: usize) -> usize {
    if k >= BRUSH.len() {
        return PAGES.len() + (k - BRUSH.len()) / 12;
    }
    PAGES.iter().position(|p| p.contains(&k)).unwrap_or(0)
}
pub fn brush(index: usize) -> Tool {
    BRUSH
        .get(index)
        .copied()
        .unwrap_or_else(|| Pour(engine::materials::registry().extras()[index - BRUSH.len()].kind))
}
pub fn tool_name(index: usize) -> &'static str {
    match brush(index) {
        Pour(kind) => &kind.material().name,
        _ => TOOLS[index],
    }
}
pub fn tool_hint(index: usize) -> &'static str {
    if let Pour(kind) = brush(index) {
        let hint = &kind.material().hint;
        if !hint.is_empty() {
            return hint;
        }
    }
    HINTS
        .get(index)
        .copied()
        .unwrap_or("Paint this material with the left mouse button.")
}
pub fn material_page(page: usize) -> [usize; 12] {
    if let Some(tools) = PAGES.get(page) {
        return *tools;
    }
    let mut tools = [0, 3, 2, 12, 17, 10, 1, 11, 27, 13, 9, 23];
    let first = (page - PAGES.len()) * 12;
    let count = engine::materials::registry()
        .extras()
        .len()
        .saturating_sub(first)
        .min(12);
    tools.rotate_right(count);
    for (i, tool) in tools[..count].iter_mut().enumerate() {
        *tool = BRUSH.len() + first + i;
    }
    tools
}
pub fn initial_tool(n: usize) -> usize {
    if n == 21 {
        if let Some(i) = engine::materials::registry()
            .extras()
            .iter()
            .position(|m| m.id == "MoonDust")
        {
            return BRUSH.len() + i;
        }
    }
    EXPERIMENTS[n - 1].1
}
pub const EXPERIMENTS: [(&str, usize, &str); 23] = [
    (
        "Breakwater",
        6,
        "Blast both supports, then chip the falling deck.",
    ),
    (
        "Dam release",
        8,
        "Cut the wooden dam and watch the water push the raft.",
    ),
    (
        "Hourglass",
        8,
        "Widen the throat or adjust friction to alter the flow.",
    ),
    (
        "Empty tank",
        0,
        "Choose a material below and drag in the tank to paint.",
    ),
    (
        "Firebox",
        3,
        "Ignite the green cloud. Pour lava into the water or snow.",
    ),
    (
        "Gold foundry",
        20,
        "Add elixir to the left pan, then heat the pink grains with fire.",
    ),
    (
        "Bloom vats",
        16,
        "Drop spores into the left pool. Heat the gel on the right.",
    ),
    (
        "Chain reaction",
        3,
        "Light one end of the red trail under the bridge.",
    ),
    (
        "Inversion",
        0,
        "Spray water on the floating grains to make them fall.",
    ),
    (
        "Breach",
        22,
        "Pour etchant on the dry shelf. Compare it with the wet side.",
    ),
    (
        "Cold front",
        17,
        "Scatter frost salt over the water and the lava.",
    ),
    (
        "Settling tanks",
        1,
        "Add sand to both tanks. Left is stone, right is inert. Try blasting the walls.",
    ),
    (
        "Deep tanks",
        1,
        "Stone walls are 2 px on the left and 8 px on the right. Add sand after the water settles.",
    ),
    (
        "Salt works",
        27,
        "Salt the left tank. Try brine on the snow, then boil off the brine with lava.",
    ),
    (
        "Ash delta",
        30,
        "Pour ash into the water, then heat the mud. Compare the resin on the right.",
    ),
    (
        "Solar flare",
        32,
        "Drop sun dust onto oil, then touch the resulting powder with fire.",
    ),
    (
        "Waterwheel",
        0,
        "Refill the left flume or pour water into the right one to reverse the wheel.",
    ),
    (
        "Steam balance",
        10,
        "Steam lifts the left bell. Add steam under the right bell to tip the beam back.",
    ),
    (
        "Impact sluice",
        0,
        "The falling stone hits the switch and releases the hatch. Try removing the stone first.",
    ),
    (
        "Light gates",
        7,
        "Erase the striped plugs to release lava, sun dust and elixir over the water.",
    ),
    (
        "Moon still",
        3,
        "Add moon dust to the water on the left. Heat the purple ink with fire to grow star salt.",
    ),
    ("Payload range",6,"Watch the press on the left. Blast the chain above the weight or break the bridge supports."),
    ("Signal works",0,"Watch the water trip the gate, the fountain change direction and the hammer light the flares."),
];
pub const PARAMS: [(&str, f32, f32); 6] = [
    ("Gravity", 0., 200.),
    ("Pressure", 0., 2400.),
    ("Viscosity", 0., 70.),
    ("Friction", 0., 2.),
    ("Cohesion", 0., 180.),
    ("Wind", -120., 120.),
];
pub const BRUSH: [Tool; 33] = [
    Pour(Water),
    Pour(Sand),
    Pour(Oil),
    Pour(Fire),
    Paint(ROCK),
    Paint(WOOD),
    Blast,
    Erase,
    Chisel,
    Pour(Smoke),
    Pour(Steam),
    Pour(Gas),
    Pour(Lava),
    Pour(Snow),
    Pour(Ore),
    Pour(Gold),
    Pour(Spore),
    Pour(Frost),
    Pour(Float),
    Pour(Spark),
    Pour(Elixir),
    Pour(Gel),
    Pour(Etch),
    Paint(WALL),
    Pour(Blood),
    Pour(Meat),
    Pour(Burning),
    Pour(Salt),
    Pour(Brine),
    Pour(Resin),
    Pour(Ash),
    Pour(Mud),
    Pour(Glow),
];
fn light_gates(w: &mut World) {
    for (x, material) in [(56, Lava), (160, Glow), (264, Elixir)] {
        for d in [-1, 1] {
            w.rect(x + 35 * d - 3, 12, 7, 40, ROCK);
            for i in 0..24 {
                w.rect(x + d * (35 - i) - 3, 52 + i, 7, 7, ROCK);
            }
            w.rect(x + d * 12 - 3, 81, 7, 12, ROCK);
            w.rect(x + d * 12 - 5, 91, 11, 4, ROCK);
        }
        w.rect(x - 8, 84, 17, 6, WALL);
        w.fill(x - 29, 20, 59, 31, material);
    }
    for x in [108, 212] {
        w.rect(x - 4, 124, 9, 56, ROCK);
        w.rect(x - 7, 120, 15, 5, ROCK);
    }
    for (x, width) in [(3, 99), (115, 91), (219, 98)] {
        w.fill(x, 148, width, 30, Water);
    }
}

fn mount(w: &mut World, axle: Cell, shape: impl Fn(i32, i32) -> bool) {
    let mut cells = solids::Cells::new();
    for y in 0..w.size.1 {
        for x in 0..w.size.0 {
            if shape(x - axle.0, y - axle.1) {
                cells.insert((x, y));
            }
        }
    }
    let mut piece = Piece::new(cells, false);
    piece.pivot = Some(axle);
    let pos = piece.origin;
    w.rigid.insert(
        piece,
        solids::Pose {
            pos,
            ..Default::default()
        },
    );
}

fn waterwheel(w: &mut World) {
    // Two head tanks with opposite outlets above the paddle tips.
    for (x, outlet, legs) in [(12, 120, [25, 100]), (181, 189, [214, 289])] {
        w.rect(x, 6, 5, 42, WOOD);
        w.rect(x + 123, 6, 5, 42, WOOD);
        w.rect(x, 46, outlet - x, 5, WOOD);
        w.rect(outlet + 12, 46, x + 128 - outlet - 12, 5, WOOD);
        for edge in [outlet - 3, outlet + 12] {
            w.rect(edge, 50, 3, 9, ROCK);
        }
        for (leg, direction) in [(legs[0], 1), (legs[1], -1)] {
            w.rect(leg - 5, 51, 17, 6, WOOD);
            w.rect(leg, 57, 7, 82, WOOD);
            for i in 0..24 {
                w.rect(leg + direction * i, 74 - i, 6, 1, WOOD);
            }
            w.rect(leg - 4, 139, 15, 6, ROCK);
            w.rect(leg - 8, 145, 23, 35, ROCK);
        }
    }
    w.fill(19, 12, 114, 32, Water);
    mount(w, (160, 106), |x, y| {
        let p = xy((x, y));
        let r = p.length();
        r <= 8.
            || (26.0..29.).contains(&r)
            || (0..8).any(|i| {
                let axis = V::from_angle(i as f32 * std::f32::consts::FRAC_PI_4);
                let (a, b) = (p.dot(axis), p.dot(axis.perp()));
                (a > 0. && a < 45. && b.abs() <= 1.6)
                    || ((41.0..45.).contains(&a) && b.abs() <= 5.5)
            })
    });
}

fn steam_balance(w: &mut World) {
    // The open-bottom bells trap rising vapor. Their skirts put the center
    // of mass below the bearing so gravity can restore the unloaded beam.
    mount(w, (160, 74), |x, y| {
        let x = x.abs();
        let pointer = x <= 1 && (-38..=0).contains(&y) || x + (y + 34).abs() <= 4;
        let skirt = (52..=54).contains(&x) || (120..=122).contains(&x);
        let brace = (x - 87).abs() + y;
        x * x + y * y <= 49
            || pointer
            || (x <= 122 && y.abs() <= 1)
            || skirt && (1..=23).contains(&y)
            || (31..=34).contains(&brace) && (1..=11).contains(&y)
    });
    // Fixed graduation marks every ten degrees, beyond the pointer's reach.
    for i in -4..=4 {
        let axis = V::from_angle((i as f32 * 10.).to_radians());
        for r in 43..=if i % 2 == 0 { 50 } else { 46 } {
            let (x, y) = cell(v(160.5, 74.5) - axis.perp() * r as f32);
            w.rect(x, y, 2, 2, WALL);
        }
    }
    for x in [73, 247] {
        w.rect(x - 45, 165, 91, 15, ROCK);
        for post in [x - 45, x + 39] {
            w.rect(post, 126, 7, 40, WALL);
            w.rect(post - 3, 122, 13, 5, ROCK);
        }
    }
    w.rect(154, 89, 13, 76, ROCK);
    w.rect(150, 86, 21, 6, WALL);
    w.rect(150, 157, 21, 8, WALL);
    w.rect(145, 165, 31, 15, ROCK);
    // A loose charge of steam in overlapping plumes. A regular fill leaves
    // a visible lattice until the first few ticks of gas diffusion.
    for (origin, radii, count) in [
        (v(72., 104.), v(30., 24.), 1900),
        (v(57., 128.), v(18., 23.), 934),
        (v(86., 133.), v(21., 26.), 1000),
    ] {
        for _ in 0..count {
            let direction = V::from_angle(w.rng.f32() * std::f32::consts::TAU);
            let p = origin + direction * radii * w.rng.f32().sqrt();
            w.add(p, Steam);
        }
    }
}

fn impact_sluice(w: &mut World) {
    // An upper reservoir, a catch basin and the switch tower.
    for x in [19, 165] {
        w.rect(x, 12, 7, 76, WALL);
        w.rect(x - 3, 8, 13, 5, ROCK);
        w.rect(x, 88, 7, 49, WOOD);
        w.rect(x - 4, 135, 15, 45, ROCK);
        for i in 0..20 {
            let d = if x == 19 { i } else { -i };
            w.rect(x + d, 107 - i, 7, 1, WOOD);
        }
    }
    w.rect(26, 79, 48, 9, WALL);
    w.rect(117, 79, 48, 9, WALL);
    w.rect(15, 171, 161, 9, ROCK);
    w.fill(29, 29, 133, 47, Water);

    for x in [218, 282] {
        w.rect(x, 23, 7, 132, WOOD);
        w.rect(x - 3, 18, 13, 6, ROCK);
        w.rect(x - 5, 154, 17, 26, ROCK);
    }
    w.rect(227, 123, 53, 9, ROCK);
    w.rect(248, 104, 11, 19, WALL);
    w.rect(249, 132, 9, 36, WOOD);
    w.rect(234, 168, 39, 12, ROCK);
    let mut part = |cells, stone, pivot, target| {
        let mut b = Piece::new(cells, stone);
        b.pivot = pivot;
        b.target = target;
        let id = b.id();
        let pos = b.origin;
        w.rigid.insert(
            b,
            solids::Pose {
                pos,
                ..Default::default()
            },
        );
        id
    };
    let plank = |x: i32, y: i32| {
        (x..x + 43)
            .flat_map(|i| (y..y + 9).map(move |j| (i, j)))
            .collect()
    };
    let hatch = part(plank(74, 79), false, Some((95, 83)), None);
    part(plank(232, 91), false, Some((253, 95)), Some(hatch));
    let weight = (242..=264)
        .flat_map(|x| (29..=51).map(move |y| (x, y)))
        .filter(|&(x, y)| (x - 253) * (x - 253) + (y - 40) * (y - 40) <= 121)
        .collect();
    part(weight, true, None, None);
}

pub fn scene(n: usize) -> World {
    let mut w = World::new((320, 180), 7);
    match n {
        1 => {
            w.rect(0, 145, 60, 35, ROCK);
            w.rect(260, 145, 60, 35, ROCK);
            w.rect(45, 70, 10, 75, WOOD);
            w.rect(265, 70, 10, 75, WOOD);
            w.rect(30, 60, 260, 10, WOOD);
            w.fill(63, 132, 194, 47, Kind::Water);
            w.fill(116, 26, 80, 33, Kind::Sand);
        }
        2 => {
            w.rect(110, 50, 5, 130, WOOD);
            w.rect(235, 145, 85, 35, ROCK);
            w.fill(1, 51, 108, 128, Kind::Water);
            w.fill(3, 30, 100, 20, Kind::Oil);
            let raft = Piece::new(
                (155..200)
                    .flat_map(|x| (130..150).map(move |y| (x, y)))
                    .collect(),
                false,
            );
            let pos = raft.origin;
            w.rigid.insert(
                raft,
                crate::solids::Pose {
                    pos,
                    ..Default::default()
                },
            );
        }
        3 => {
            for x in 0..30 {
                for i in [x, 63 - x] {
                    w.rect(i * 5, (x / 2 + 8) * 5, 5, 35, ROCK)
                }
            }
            w.fill(75, 2, 170, 68, Sand);
        }
        4 => {}
        5 => {
            w.rect(0, 25, 105, 5, ROCK);
            w.rect(120, 25, 80, 5, ROCK);
            w.rect(215, 25, 105, 5, ROCK);
            w.rect(120, 135, 10, 45, ROCK);
            w.rect(210, 145, 10, 35, ROCK);
            w.rect(70, 105, 5, 75, WOOD);
            w.fill(3, 155, 64, 23, Kind::Oil);
            w.fill(135, 159, 68, 19, Kind::Water);
            w.fill(232, 150, 78, 28, Kind::Snow);
            w.fill(16, 38, 65, 12, Kind::Gas);
            w.fill(16, 152, 14, 7, Kind::Fire);
        }
        6 => {
            w.rect(100, 110, 5, 70, ROCK);
            w.rect(205, 110, 5, 70, ROCK);
            w.rect(310, 110, 5, 70, ROCK);
            w.fill(8, 150, 84, 28, Kind::Sand);
            w.fill(115, 150, 84, 28, Kind::Ore);
            w.fill(220, 151, 84, 26, Kind::Water);
            w.fill(231, 66, 60, 10, Kind::Gold);
        }
        7 => {
            w.rect(0, 25, 145, 5, ROCK);
            w.rect(175, 25, 145, 5, ROCK);
            w.rect(155, 110, 10, 70, ROCK);
            w.fill(5, 144, 145, 35, Kind::Water);
            w.fill(171, 144, 144, 35, Kind::Gel);
        }
        8 => {
            w.rect(0, 85, 20, 95, ROCK);
            w.rect(300, 85, 20, 95, ROCK);
            w.rect(20, 85, 280, 10, WOOD);
            w.rect(20, 160, 280, 5, WOOD);
            w.fill(30, 152, 260, 6, Kind::Spark);
            w.fill(35, 138, 14, 13, Kind::Spark);
            w.fill(35, 58, 16, 26, Kind::Sand);
            w.fill(83, 138, 14, 13, Kind::Spark);
            w.fill(83, 58, 16, 26, Kind::Sand);
            w.fill(131, 138, 14, 13, Kind::Spark);
            w.fill(131, 58, 16, 26, Kind::Sand);
            w.fill(179, 138, 14, 13, Kind::Spark);
            w.fill(179, 58, 16, 26, Kind::Sand);
            w.fill(227, 138, 14, 13, Kind::Spark);
            w.fill(227, 58, 16, 26, Kind::Sand);
            w.fill(275, 138, 14, 13, Kind::Spark);
            w.fill(275, 58, 16, 26, Kind::Sand);
        }
        9 => {
            w.rect(0, 85, 145, 10, ROCK);
            w.rect(175, 85, 145, 10, ROCK);
            w.fill(10, 45, 118, 34, Kind::Float);
            w.fill(194, 98, 114, 32, Kind::Sand);
            w.fill(8, 159, 145, 20, Kind::Water);
        }
        10 => {
            w.rect(0, 100, 320, 10, ROCK);
            w.rect(140, 40, 10, 60, ROCK);
            w.rect(205, 110, 10, 70, WOOD);
            w.fill(8, 76, 125, 22, Kind::Water);
            w.fill(225, 135, 80, 40, Kind::Sand);
        }
        11 => {
            w.rect(155, 85, 10, 95, ROCK);
            w.fill(5, 143, 145, 34, Kind::Water);
            w.fill(171, 143, 142, 34, Kind::Lava);
        }
        12 | 13 => {
            for x in [42, 202] {
                let mat = if n == 12 && x == 202 { WALL } else { ROCK };
                let t = if n == 12 {
                    7
                } else if x == 42 {
                    2
                } else {
                    8
                };
                w.rect(x - t, 32, t, 130, mat);
                w.rect(x + 76, 32, t, 130, mat);
                w.rect(x - t, 162, 76 + 2 * t, t, mat);
                w.fill(x + 2, 130, 72, 30, Sand);
                let depth = if n == 12 { 73 } else { 111 };
                w.fill(x + 2, 125 - depth, 72, depth, Water);
            }
        }
        14 => {
            w.rect(156, 88, 8, 92, WALL);
            w.fill(5, 144, 146, 34, Water);
            w.fill(170, 154, 142, 24, Brine);
            w.fill(185, 120, 106, 20, Snow);
        }
        15 => {
            w.rect(156, 85, 8, 95, WALL);
            w.fill(3, 139, 150, 39, Water);
            w.fill(172, 149, 142, 28, Resin);
            w.rect(210, 80, 40, 6, WOOD);
            w.rect(224, 86, 5, 94, WOOD);
        }
        16 => {
            w.rect(60, 100, 8, 80, WOOD);
            w.rect(252, 100, 8, 80, WOOD);
            w.fill(72, 154, 176, 23, Oil);
            w.fill(270, 143, 43, 31, Glow);
        }
        17 => waterwheel(&mut w),
        18 => steam_balance(&mut w),
        19 => impact_sluice(&mut w),
        20 => light_gates(&mut w),
        21 => {
            // Open mixing vat, heated still and a cool receiver for falling crystals.
            w.rect(12, 65, 5, 99, WALL);
            w.rect(12, 164, 296, 5, WALL);
            w.rect(103, 65, 5, 99, WALL);
            w.rect(204, 80, 5, 84, WALL);
            w.rect(303, 24, 5, 140, WALL);
            w.rect(118, 20, 190, 5, WALL);
            w.rect(118, 25, 5, 19, WALL);
            w.fill(19, 119, 82, 43, Water);
            let pack = engine::materials::registry();
            if let Some(ink) = pack.get("MoonInk") {
                w.fill(110, 125, 92, 37, ink);
            }
            if let Some(mist) = pack.get("DreamMist") {
                w.fill(217, 34, 78, 25, mist);
            }
            if let Some(salt) = pack.get("StarSalt") {
                w.fill(225, 151, 62, 10, salt);
            }
        }
        22 | 23 => {
            let mut x = 0;
            for p in &entities::catalog().prefabs {
                if (n == 23) != p.blueprint.scripts().next().is_some() {
                    continue;
                }
                let (width, height) = p.blueprint.size();
                if x == 0 && width <= 316 {
                    x = 4;
                }
                if x + width > 320 || height > 180 {
                    continue;
                }
                p.blueprint
                    .place(&mut w, (x, 180 - height), None)
                    .expect("validated plan fits clear tank");
                x += width + 7;
            }
        }
        _ => panic!("invalid scene"),
    };
    w.release();
    w.rebuild();
    w
}
