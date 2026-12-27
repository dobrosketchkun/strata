use crate::{
    fluid::Kind::{self, *},
    solids::Piece,
    world::{
        Tool::{self, *},
        World,
    },
    *,
};
pub const HINTS: [&str; 24] = [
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
];
pub const TOOLS: [&str; 24] = [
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
];
pub const PAGES: [[usize; 12]; 2] = [
    [0, 1, 2, 3, 4, 5, 13, 12, 11, 10, 9, 23],
    [20, 14, 15, 16, 21, 22, 17, 18, 19, 0, 3, 23],
];
pub const EXPERIMENTS: [(&str, usize, &str); 13] = [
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
];
pub const PARAMS: [(&str, f32, f32); 6] = [
    ("Gravity", 0., 200.),
    ("Pressure", 0., 2400.),
    ("Viscosity", 0., 70.),
    ("Friction", 0., 2.),
    ("Cohesion", 0., 180.),
    ("Wind", -120., 120.),
];
pub const BRUSH: [Tool; 24] = [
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
];
pub fn scene(n: usize) -> World {
    let mut w = World::new((320, 180), false, 7);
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
        _ => panic!("invalid scene"),
    };
    w.release();
    w.rebuild();
    w
}
