//! Shared CPU lighting. Only the composited material IDs are sampled, so moving
//! pieces, cut terrain and fluid all affect the very next rendered frame.
use super::*;
use macroquad::math::Vec4;

const STEP: usize = 4;
const WATER: u8 = PARTICLE_ID + Water as u8;
const SMOKE: u8 = PARTICLE_ID + Smoke as u8;
const STEAM: u8 = PARTICLE_ID + Steam as u8;
const FIRE: u8 = PARTICLE_ID + Fire as u8;
const BURNING: u8 = PARTICLE_ID + Burning as u8;
const LAVA: u8 = PARTICLE_ID + Lava as u8;
const DUST: u8 = PARTICLE_ID + Glow as u8;
const ELIXIR: u8 = PARTICLE_ID + Elixir as u8;

fn solid(id: u8) -> bool {
    matches!(id, ROCK | WOOD | ORE | WALL | LAMP | 28..=34 | 48)
}

fn light(r: f32, g: f32, b: f32) -> Vec4 {
    Vec4::new(r, g, b, 0.)
}

#[derive(Default)]
pub(super) struct LightMap {
    stride: usize,
    phase: (usize, usize),
    incoming: Vec<Vec4>,
    outgoing: Vec<Vec4>,
    transmission: Vec<f32>,
    beam: Vec<u8>,
}

impl LightMap {
    fn reset(&mut self, (w, h): Cell, (x, y): Cell) {
        // Lock samples to world space so a one-pixel camera pan does not
        // regroup lights or move shadows. One black guard cell on every side.
        self.phase = (
            x.rem_euclid(STEP as i32) as usize,
            y.rem_euclid(STEP as i32) as usize,
        );
        self.stride = (w as usize + self.phase.0).div_ceil(STEP) + 2;
        let n = self.stride * ((h as usize + self.phase.1).div_ceil(STEP) + 2);
        self.incoming.resize(n, Vec4::ZERO);
        self.incoming.fill(Vec4::ZERO);
        self.outgoing.resize(n, Vec4::ZERO);
        self.outgoing.fill(Vec4::ZERO);
        self.transmission.resize(n, 1.);
        self.transmission.fill(1.);
    }
    fn index(&self, x: usize, y: usize) -> usize {
        (1 + (y + self.phase.1) / STEP) * self.stride + 1 + (x + self.phase.0) / STEP
    }
    fn emit(&mut self, i: usize, color: Vec4) {
        self.outgoing[i] = self.outgoing[i].max(color);
        self.incoming[i] = self.outgoing[i];
    }
    fn collect(
        &mut self,
        ids: &[u8],
        width: usize,
        tick: usize,
        biome: Option<(&worldgen::Map, i32)>,
        materials: &[engine::materials::Material],
    ) -> bool {
        let t = tick as f32;
        let pulse = light(134., 30., 6.) * (0.65 + 0.3 * (t * 0.5).sin());
        let flame = light(155., 60., 9.) * (0.91 + 0.09 * (t * 0.42).sin());
        let mut active = false;
        for (y, row) in ids.chunks_exact(width).enumerate() {
            for (x, &id) in row.iter().enumerate() {
                if id == AIR {
                    continue;
                }
                let i = self.index(x, y);
                if solid(id) {
                    self.transmission[i] = 0.;
                } else if matches!(id, WATER | SMOKE | STEAM) {
                    self.transmission[i] *= 0.94;
                }
                let color = match id {
                    LAMP if biome
                        .is_some_and(|(layout, y0)| layout.at(y0 + y as i32).style == Bloom) =>
                    {
                        light(164., 45., 83.)
                    }
                    LAMP => light(173., 92., 18.),
                    30 | 50 => pulse,
                    id if (PARTICLE_ID..128).contains(&id)
                        && materials[(id - PARTICLE_ID) as usize].glow != 0 =>
                    {
                        let [_, r, g, b] =
                            materials[(id - PARTICLE_ID) as usize].glow.to_be_bytes();
                        light(r as f32, g as f32, b as f32)
                    }
                    FIRE | BURNING => flame,
                    LAVA => light(178., 42., 5.),
                    DUST => light(92., 64., 13.),
                    ELIXIR => light(82., 8., 63.),
                    _ => continue,
                };
                self.emit(i, color);
                active = true;
            }
        }
        active
    }
    // Forward and backward sweeps let light bend around corners. Opaque cells
    // receive light on their faces but can only transmit their own emission.
    fn propagate(&mut self) {
        let s = self.stride;
        let end = self.outgoing.len() - s;
        for reverse in [false, true] {
            for row in (s..end).step_by(s) {
                for x in 1..s - 1 {
                    let i = if reverse {
                        self.outgoing.len() - 1 - (row + x)
                    } else {
                        row + x
                    };
                    let (up, side) = if reverse {
                        (i + s, i + 1)
                    } else {
                        (i - s, i - 1)
                    };
                    let a = self.outgoing[up].max(self.outgoing[side]) * 0.76;
                    let b = self.outgoing[up - 1].max(self.outgoing[up + 1]) * 0.68;
                    let incoming = a.max(b);
                    self.incoming[i] = self.incoming[i].max(incoming);
                    self.outgoing[i] = self.outgoing[i].max(incoming * self.transmission[i]);
                }
            }
        }
    }
    // Trace the main beam at full pixel resolution. A single-pixel plank
    // should split the cone, and a narrow hole should let light through.
    fn headlamp(&mut self, ids: &[u8], size: Cell, pos: V, target: V) {
        self.beam.resize(ids.len(), 0);
        self.beam.fill(0);
        let dir = (target - pos).normalize_or_zero();
        if dir == V::ZERO {
            return;
        }
        for ray in -112..=112 {
            let f = ray as f32 / 112.;
            let step = (dir + dir.perp() * (0.48 * f)).normalize() * 0.75;
            let mut power = 62. * (1. - f * f);
            let mut p = pos;
            for d in 0..128 {
                p += step;
                let (x, y) = cell(p);
                if x < 0 || y < 0 || x >= size.0 || y >= size.1 {
                    break;
                }
                let i = (x + y * size.0) as usize;
                let id = ids[i];
                let hit = solid(id);
                let k = if hit {
                    2.5
                } else if id == AIR {
                    0.72
                } else {
                    1.15
                };
                let strength = power * (1. - d as f32 / 128.) * k;
                self.beam[i] = self.beam[i].max(strength as u8);
                if hit {
                    break;
                }
                if matches!(id, SMOKE | WATER | STEAM) {
                    power *= 0.948
                }
            }
        }
    }
    fn shade(&self, rgb: &mut [u32], ids: &[u8], width: usize, tick: usize, world_x: i32) {
        for (y, row) in rgb.chunks_exact_mut(width).enumerate() {
            let gy = y + self.phase.1 + STEP / 2;
            let v = (gy % STEP) as f32 / STEP as f32;
            let start = (gy / STEP) * self.stride;
            let sample =
                |x: usize| self.incoming[start + x].lerp(self.incoming[start + x + self.stride], v);
            let mut x = 0;
            while x < width {
                let gx = x + self.phase.0 + STEP / 2;
                let end = (x + STEP - gx % STEP).min(width);
                let left = sample(gx / STEP);
                let right = sample(gx / STEP + 1);
                if left.max(right).max_element() < 1. {
                    x = end;
                    continue;
                }
                let delta = (right - left) * (1. / STEP as f32);
                let mut illumination = left + delta * (gx % STEP) as f32;
                while x < end {
                    let i = y * width + x;
                    let id = ids[i];
                    let mut c = illumination;
                    if id == WATER && y > 0 && ids[i - width] == AIR {
                        let phase = (world_x + x as i32)
                            .wrapping_add((tick / 3) as i32)
                            .rem_euclid(17);
                        if phase < 5 {
                            c = c * 1.6 + light(17., 29., 31.);
                        }
                    } else if id == LAVA && y > 0 && ids[i - width] == AIR {
                        let wave = (world_x + x as i32)
                            .wrapping_sub((tick / 4) as i32)
                            .rem_euclid(23);
                        c = light(255., if wave < 7 { 155. } else { 86. }, 12.);
                    } else if matches!(id, LAVA | DUST | ELIXIR | BURNING | FIRE) {
                        c *= 0.32;
                    }
                    row[x] = screen(row[x], c);
                    illumination += delta;
                    x += 1;
                }
            }
        }
        for (pixel, &beam) in rgb.iter_mut().zip(&self.beam) {
            if beam != 0 {
                *pixel = screen(*pixel, light(1., 0.88, 0.54) * beam as f32);
            }
        }
    }
}

// Screen blending keeps highlights and material texture visible in bright pools.
fn screen(rgb: u32, c: Vec4) -> u32 {
    let [_, r, g, b] = rgb.to_be_bytes();
    let channel = |a: u8, b: f32| a + (((255 - a) as u16 * b as u8 as u16) >> 8) as u8;
    u32::from_be_bytes([0, channel(r, c.x), channel(g, c.y), channel(b, c.z)])
}

impl Canvas {
    pub(super) fn illuminate(
        &mut self,
        w: &World,
        offset: Cell,
        origin: Cell,
        mine: Option<(&Mine, V)>,
    ) {
        let world = (offset.0 + origin.0, offset.1 + origin.1);
        if self.lighting {
            let size = (self.w, self.h);
            let map = &mut self.lights;
            map.reset(size, world);
            let mut active = map.collect(
                &self.ids,
                self.w as usize,
                w.tick,
                mine.map(|(g, _)| (g.map.as_ref(), world.1)),
                w.materials().materials(),
            );
            let mut source = |p: V, color: Vec4| {
                if point_in(p, xy(size)) {
                    map.emit(map.index(p.x as usize, p.y as usize), color);
                    active = true;
                }
            };
            for &(p, _, born) in &w.blasts {
                let fade = (1. - (w.tick - born) as f32 / 16.).max(0.);
                source(p - xy(offset), light(255., 159., 60.) * fade);
            }
            if let Some((g, aim)) = mine {
                use crate::monsters::Species::*;
                let head = g.pos - g.viewport() - v(0., 9.);
                source(head, light(38., 32., 16.));
                if g.thrust && !g.grounded {
                    source(head + v(0., 10.), light(8., 59., 67.))
                }
                for m in &g.wildlife.mobs {
                    let color = match m.kind {
                        Wisp => light(18., 82., 120.),
                        Eye | Drake => light(112., 42., 7.),
                        Wing | Puff => light(95., 21., 76.),
                        Spitter => light(75., 98., 11.),
                        Tick | Ox => light(114., 24., 8.),
                    };
                    let power = if m.windup > 0 {
                        1.
                    } else if matches!(m.kind, Wisp | Eye) {
                        0.64
                    } else {
                        0.08
                    };
                    source(m.pos - xy(offset), color * power);
                }
                for b in &g.powers.bolts {
                    let [_, r, green, blue] = b.material.material().color.to_be_bytes();
                    source(
                        b.pos - g.viewport(),
                        light(r as f32, green as f32, blue as f32) * 0.6,
                    );
                }
                for s in &g.wildlife.shots {
                    source(
                        s.pos - xy(offset),
                        match s.material {
                            Etch => light(73., 114., 16.),
                            Frost => light(30., 90., 120.),
                            Fire | Burning => light(128., 49., 9.),
                            other => {
                                let [_, r, g, b] = other.material().color.to_be_bytes();
                                light(r as f32, g as f32, b as f32) * 0.35
                            }
                        },
                    );
                }
                map.headlamp(&self.ids, size, head, aim - g.viewport());
            } else {
                map.beam.clear();
            }
            if active || mine.is_some() {
                map.propagate();
                map.shade(&mut self.rgb, &self.ids, self.w as usize, w.tick, world.0);
                self.embers(world.0, w.tick);
            }
        }
        for &(p, r, born) in &w.blasts {
            self.burst(p - xy(offset), r, w.tick - born);
        }
    }

    // One possible ember per six world columns. Trace up from hot surfaces
    // so a ceiling catches the sparks. Pausing freezes their animation.
    fn embers(&mut self, world_x: i32, tick: usize) {
        let width = self.w as usize;
        for x in ((-world_x).rem_euclid(6) as usize..width).step_by(6) {
            let seed = ((world_x + x as i32) as u32).wrapping_mul(0x9e3779b9);
            let age = tick.wrapping_add((seed >> 16) as usize) % 64;
            if age >= 45 {
                continue;
            }
            let height = 1 + age / 2;
            for y in height..self.h as usize {
                let i = y * width + x;
                if !matches!(self.ids[i], LAVA | BURNING | FIRE) || self.ids[i - width] != AIR {
                    continue;
                }
                if (1..=height).any(|d| solid(self.ids[i - d * width])) {
                    continue;
                }
                let drift = (2. * (age as f32 * 0.12 + (seed % 13) as f32).sin()).round() as i32;
                if let Some(j) = self.index((x as i32 + drift, (y - height) as i32)) {
                    if self.ids[j] == AIR {
                        self.rgb[j] = blend(self.rgb[j], 0xffb546, 1. - age as f32 / 45.);
                    }
                }
                break;
            }
        }
    }

    fn burst(&mut self, p: V, radius: f32, age: usize) {
        let t = age as f32;
        let scale = (radius / 10.).clamp(0.55, 2.);
        for i in 0..48 {
            let n = V::from_angle(i as f32 * std::f32::consts::TAU / 48.);
            if age < 8 {
                let r = (4. + t * 1.6) * scale;
                let q = p + n * r;
                if let Some(j) = self.index(cell(q)) {
                    self.rgb[j] = blend(self.rgb[j], 0xffe49a, 1. - t / 8.);
                }
            }
            if i < 19 && i >= age {
                let delta = V::from_angle(i as f32 * 2.391)
                    * ((t + 2.) * (0.43 + (i % 5) as f32 * 0.19) * scale);
                let q = p + delta + v(0., 0.026 * t * t);
                self.line(q, q + delta * 0.15, blend(0xfff7ad, 0xed4c16, t / 19.), 0)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_returns_immediately_when_a_wall_opens() {
        let mut w = World::new((61, 37), 1);
        let mut canvas = Canvas::new(w.size);
        w.rect(11, 17, 3, 3, LAMP);
        w.rect(21, 0, 1, 37, WALL);
        let probe = (29, 18);
        let render = |c: &mut Canvas, w: &World| {
            c.render(w, (0, 0), (-47, -17), None);
            c.inspect(probe).1
        };
        canvas.lighting = false;
        let dark = render(&mut canvas, &w);
        canvas.lighting = true;
        assert_eq!(render(&mut canvas, &w), dark);
        w.rect(21, 11, 1, 14, AIR);
        let lit = render(&mut canvas, &w);
        assert!(lit > dark);
        w.rect(21, 0, 1, 37, WOOD);
        assert_eq!(render(&mut canvas, &w), dark);
    }

    #[test]
    fn beam_resolves_a_pixel_slit_and_tracks_aim() {
        let mut map = LightMap::default();
        let size = (91, 43);
        let mut ids = vec![AIR; 91 * 43];
        let p = v(10.5, 21.5);
        for y in 0..43 {
            ids[y * 91 + 30] = WOOD;
        }
        let mid = 21 * 91 + 54;
        map.headlamp(&ids, size, p, p + V::X);
        assert_eq!(map.beam[mid], 0);
        assert!(map.beam[21 * 91 + 30] > 0);
        ids[21 * 91 + 30] = AIR;
        map.headlamp(&ids, size, p, p + V::X);
        assert!(map.beam[mid] > 0);
        assert_eq!(map.beam[mid + 91 * 5], 0);
        map.headlamp(&ids, size, p, p - V::X);
        assert_eq!(map.beam[mid], 0);
        assert!(map.beam[21 * 91 + 4] > 0);
    }

    #[test]
    fn effects_preserve_the_inspector_and_pause_with_the_simulation() {
        let mut w = World::new((79, 53), 1);
        w.fill(10, 32, 54, 12, Lava);
        w.blasts.push((v(30., 22.), 10., 0));
        let mut c = Canvas::new(w.size);
        c.layers(&w, (0, 0), (0, 0), None);
        let ids = c.ids.clone();
        let raw = c.rgb.clone();
        c.render(&w, (0, 0), (0, 0), None);
        assert_eq!(ids, c.ids);
        assert_ne!(raw, c.rgb);
        let first = c.rgb.clone();
        c.render(&w, (0, 0), (0, 0), None);
        assert_eq!(first, c.rgb);
        w.tick += 7;
        c.render(&w, (0, 0), (0, 0), None);
        assert_ne!(first, c.rgb);
        assert_eq!(ids, c.ids);
    }

    #[test]
    fn diffuse_light_stays_fixed_during_camera_pan() {
        let mut w = World::new((83, 46), 1);
        w.rect(27, 20, 4, 4, LAMP);
        let mut canvas = Canvas::new((53, 33));
        let mut samples = Vec::new();
        for x in 0..8 {
            canvas.render(&w, (x, 3), (-73, -90), None);
            samples.push(canvas.inspect((42 - x, 18)).1);
        }
        assert!(samples.iter().all(|&c| c == samples[0]));
    }
}
