use crate::{
    fluid::Kind::{self, *},
    terrain::{noise, CH, CW},
    *,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum Region {
    Pines,
    Sump,
    Rime,
    Bloom,
    Caldera,
}
use Region::*;
pub const REGIONS: [Region; 5] = [Pines, Sump, Rime, Bloom, Caldera];
impl Region {
    /// Visual and landmark style. Several authored biomes can share one style.
    pub fn at(y: i32) -> Self {
        worldgen::active().at(y).style
    }
    pub fn site(self) -> V {
        worldgen::active()
            .style(self)
            .map_or(mine::START, |b| b.site)
    }
    pub fn deposits(self) -> &'static [Kind] {
        worldgen::active()
            .style(self)
            .map_or(&[], |b| b.deposits.as_slice())
    }
}
fn ridge(map: &worldgen::Map, seed: u32, x: i32) -> i32 {
    let fade = ((x - 144).abs() as f64 / 55. - 0.45).clamp(0., 1.);
    map.ground
        + (fade
            * (noise(seed, x as f64, 0., 85., 1.) * 23.
                + noise(seed.wrapping_add(73), x as f64, 0., 24., 1.) * 6.)) as i32
}
// The same world-space samples are evaluated on both sides of a page seam.
pub fn landscape(
    map: &worldgen::Map,
    seed: u32,
    base: Cell,
    cells: &mut [u8],
    fill: &mut [Option<Kind>],
) {
    let (x0, y0) = base;
    for i in 0..CW {
        let x = x0 + i;
        let ground = ridge(map, seed, x);
        let column = noise(seed.wrapping_add(64), x as f64, 0., 21., 1.) as f32;
        let spike = (x.rem_euclid(31) - 15).abs() as f32;
        for j in 0..CH {
            let y = y0 + j;
            let k = (i + j * CW) as usize;
            let biome = map.at(y);
            let region = biome.style;
            let mut put = |m, kind| {
                cells[k] = m;
                fill[k] = kind;
            };
            if y < ground {
                put(AIR, None);
                continue;
            }
            if y < ground + 24 {
                put(ROCK, None);
                if y > ground + 6 && y < ground + 11 && column > 0.47 {
                    put(AIR, Some(Mud))
                }
            }
            // The landing has a winding route to daylight and a second drop
            // below the bridge. Both passages stay open across landmarks.
            if (ground..40).contains(&y) {
                let shaft =
                    144. + 58. * ((-y as f32) / 150.).clamp(0., 1.) + 9. * (y as f32 / 35.).sin();
                if (x as f32 - shaft).abs() < 14. {
                    put(AIR, None)
                }
            }
            if y < 165 {
                continue;
            }
            let depth = y - biome.site.y as i32;
            let dx = x - 144;
            let site = depth.abs() < 108 && dx.abs() < 197 && y >= map.deep_start;
            if site {
                let side = ((dx.abs() - 141).max(0) as f32 * 0.65) as i32;
                let roof = match region {
                    Rime => {
                        -89 + (column * 12.) as i32
                            + ((9. - spike).max(0.) * (3.5 + column * 2.)) as i32
                    }
                    Bloom => -97 + (column * 13.) as i32,
                    _ => -93 + (column * 19.) as i32,
                } + side;
                let bank = match region {
                    Caldera => (column * 32.) as i32 / 7 * 7,
                    Bloom => (column * 13.) as i32,
                    _ => (column * 8.) as i32,
                };
                let floor = if dx.abs() < 34 { 0 } else { bank - side / 2 };
                if depth >= roof && depth < floor {
                    put(AIR, None)
                } else if depth >= floor && depth < floor + 22 || (roof - 12..roof).contains(&depth)
                {
                    put(ROCK, None)
                }
                if region == Rime && dx.abs() > 38 && (floor - 4..floor).contains(&depth) {
                    put(AIR, Some(Snow))
                }
                if region == Caldera && (-46..40).contains(&depth) {
                    let shoreline = 65 + (depth + 4).max(0) / 2;
                    let bed = 22 + (column * 13.) as i32;
                    if dx.abs() > shoreline && dx.abs() < 188 {
                        if depth < -4 {
                            put(AIR, None)
                        } else if depth < bed {
                            put(AIR, Some(Lava))
                        } else {
                            put(ROCK, None)
                        }
                    } else if depth >= floor {
                        put(ROCK, None)
                    }
                }
                if region == Bloom && (-96..-58).contains(&dx) && (0..14).contains(&depth) {
                    put(AIR, Some(Gel));
                }
            }
            let center = 188. + 12. * ((y - 165) as f32 / 54.).sin();
            if (x as f32 - center).abs() < 13. {
                put(AIR, None)
            }
        }
    }
    let mut put = |x: i32, y: i32, m: u8, f: Option<Kind>| {
        if (x0..x0 + CW).contains(&x) && (y0..y0 + CH).contains(&y) {
            let k = ((y - y0) * CW + x - x0) as usize;
            cells[k] = m;
            fill[k] = f;
        }
    };
    if y0 < map.ground + 36 && y0 + CH > map.ground - 120 {
        for a in (x0 - 40).div_euclid(64)..=(x0 + CW + 40).div_euclid(64) {
            let mut rng = fastrand::Rng::with_seed((a as u64).wrapping_mul(87103) ^ seed as u64);
            let x = 64 * a + rng.i32(8..54);
            if (110..235).contains(&x) {
                continue;
            }
            let y = ridge(map, seed, x);
            let h = rng.i32(42..92);
            for n in -6..h {
                let span = if n < h / 4 { 2 } else { 1 };
                for u in -span..=span {
                    put(x + u, y - n, WOOD, None)
                }
                if n > h / 4 {
                    let w = (h - n) / 5 + (n % 12) / 2;
                    // Contiguous rows keep loose needles from waking as
                    // individual rigid bodies on the first nearby blast.
                    for u in -w + rng.i32(0..3)..=w - rng.i32(0..3) {
                        put(x + u, y - n, WOOD, None)
                    }
                }
            }
            for u in -2..=2 {
                for t in 0..4 {
                    put(x + u, y - h / 2 - t, AIR, Some(Resin))
                }
            }
        }
        for x in [181, 220] {
            for y in map.ground - 22..map.ground + 21 {
                for u in 0..3 {
                    put(x + u, y, WOOD, None)
                }
            }
        }
        for x in 179..225 {
            for y in map.ground - 25..map.ground - 21 {
                put(x, y, WOOD, None)
            }
        }
        for x in 197..201 {
            for y in map.ground - 21..map.ground - 17 {
                put(x, y, LAMP, None)
            }
        }
    }
    for biome in map.biomes.iter().skip(2) {
        let y = biome.site.y as i32;
        if y < y0 - 100 || y > y0 + CH + 100 || x0 > 350 || x0 + CW < -45 {
            continue;
        }
        let region = biome.style;
        if region == Bloom {
            for (x, h, w) in [(23, 56, 33), (83, 29, 21), (252, 53, 35), (307, 24, 19)] {
                for t in -17..h {
                    for u in -3..=3 {
                        put(x + u, y - t, WOOD, None)
                    }
                }
                for u in -w..=w {
                    let height = 3 + ((w * w - u * u) as f32).sqrt() as i32 / 2;
                    for t in 0..height {
                        put(
                            x + u,
                            y - h - t,
                            if t == 0 && u % 5 == 0 { LAMP } else { WOOD },
                            None,
                        )
                    }
                    if u.abs() < w - 5 {
                        put(x + u, y - h - height, AIR, Some(Spore))
                    }
                }
            }
        }
        if region == Caldera {
            for (x, h, w) in [(4, 47, 14), (67, 23, 19), (242, 40, 21), (295, 33, 10)] {
                for t in -32i32..h {
                    let drift = ((t as f32 * 0.08).sin() * 2.) as i32;
                    let foot = (-t).max(0) / 4;
                    for u in -foot..w + foot {
                        if t < h - (u - w / 2).abs() / 3 {
                            put(x + u + drift, y - t, ROCK, None)
                        }
                    }
                }
                for t in 1..9 {
                    put(
                        x + w / 2,
                        y - h - t,
                        AIR,
                        Some(if t < 5 { Fire } else { Smoke }),
                    )
                }
            }
        }
        // Sealed, breakable mineral pockets under the ledges.
        for (idx, &material) in biome.deposits.iter().enumerate() {
            let x = [115, 221, 62, 264, 12, 311, -23][idx];
            let mut rng = fastrand::Rng::with_seed(seed as u64 ^ (idx * 3583) as u64 ^ y as u64);
            let cy = y + rng.i32(48..86);
            let slope = rng.f32() - 0.5;
            let radius = rng.i32(68..147);
            for u in -17..=17 {
                let bend = (slope * u as f32 + (u as f32 * 0.35).sin() * 2.) as i32;
                for t in -13..=13 {
                    let r = u * u + 2 * t * t + rng.i32(-12..13);
                    if r < radius {
                        put(x + u, cy + t + bend, AIR, Some(material))
                    } else if r < radius + 118 {
                        put(x + u, cy + t + bend, ROCK, None)
                    }
                }
            }
        }
    }
}
