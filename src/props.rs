use crate::{
    solids::{Handle, Piece, Pose},
    terrain::{Page, CH, CW},
    world::World,
    *,
};

#[derive(Clone, Copy, Debug)]
pub struct Chain {
    pub anchor: V,
    pub length: f32,
    pub links: u8,
}

#[derive(Clone, Copy, Debug)]
pub enum Prop {
    Crate,
    Keg { armed: bool },
    Weight(Option<Chain>),
}

pub const HOOK: V = V::new(0., -4.5);
impl Prop {
    pub fn chain(self) -> Option<Chain> {
        if let Self::Weight(chain) = self {
            chain
        } else {
            None
        }
    }
    pub fn armed(self) -> bool {
        matches!(self, Self::Keg { armed: true })
    }
    pub fn id(self) -> u8 {
        match self {
            Self::Crate => 28,
            Self::Keg { armed: false } => 29,
            Self::Keg { armed: true } => 30,
            Self::Weight(None) => 31,
            Self::Weight(Some(c)) => 31 + c.links,
        }
    }
    pub fn color(self, (x, y): Cell, tick: usize) -> u32 {
        match self {
            Self::Crate => match (x, y) {
                (0 | 9, 0 | 9) => 0x29333d,
                (_, 0) => 0xffdc8b,
                (0 | 9, _) | (_, 9) => 0x7f4928,
                _ if x == y || x + y == 9 => 0xf3b653,
                _ if x % 3 == 0 => 0x603425,
                _ => 0xad622f,
            },
            Self::Keg { armed } => match (x, y) {
                (_, 0 | 7) => 0x392533,
                (_, 1 | 6) => 0x9bacb8,
                (3 | 4, 3 | 4) if armed && tick % 10 < 5 => 0xffffff,
                (3 | 4, 2..=5) | (2 | 5, 3 | 4) => {
                    if armed {
                        0xff6318
                    } else {
                        0xffdc66
                    }
                }
                (1, _) => 0xff6042,
                (7, _) => 0x771b2b,
                _ => 0xc32935,
            },
            Self::Weight(chain) => match (x, y) {
                (_, 0 | 1) => 0xb1dce3,
                (_, 7 | 8) => 0x28374d,
                (1 | 7, _) => 0x7995ac,
                (_, 4) if chain.is_some_and(|c| (2..2 + c.links as i32 * 2).contains(&x)) => {
                    0xffb54d
                }
                (_, 4) => 0x141c2a,
                _ => 0x43596b,
            },
        }
    }
    pub fn spawn(self, w: &mut World, pos: V) -> Handle {
        let n = match self {
            Self::Crate => 10,
            Self::Keg { .. } => 8,
            Self::Weight(_) => 9,
        };
        let cells = (0..n)
            .flat_map(|x| (0..n).map(move |y| (x, y)))
            .filter(|&(x, y)| match self {
                Self::Crate => true,
                Self::Keg { .. } => !(x == 0 || x == 7) || (1..7).contains(&y),
                Self::Weight(_) => (x - 4) * (x - 4) + (y - 4) * (y - 4) <= 20,
            })
            .collect();
        let mut piece = Piece::new(cells, matches!(self, Self::Weight(_)));
        piece.prop = Some(self);
        w.rigid.insert(
            piece,
            Pose {
                pos,
                ..Default::default()
            },
        )
    }
    pub fn weight(anchor: V, length: f32) -> Self {
        Self::Weight(Some(Chain {
            anchor,
            length,
            links: 3,
        }))
    }
}

// A prop is generated once, by the page owning its original center. Its
// subsequent location and damage state belong to the moving piece.
pub fn populate(seed: u32, k: Cell, page: &Page, offset: V, w: &mut World) {
    let start = xy((k.0 * CW, k.1 * CH));
    let inside = |p: V| point_in(p - start, xy((CW, CH)));
    for (p, prop) in [
        (v(131., 91.), Prop::Crate),
        (v(192., 90.), Prop::Keg { armed: false }),
        (
            v(181.5, 71.),
            Prop::weight(v(181.5, 40.5) - start + offset, 26.),
        ),
    ] {
        if inside(p) {
            prop.spawn(w, p - start + offset);
        }
    }
    if (0..=4).contains(&k.0) && (0..=2).contains(&k.1) {
        return;
    }
    let mut rng = fastrand::Rng::with_seed(
        ((k.0 as u32 as u64) << 32 | k.1 as u32 as u64)
            ^ (seed as u64).wrapping_mul(0xe4365aad317fc261),
    );
    let pick = rng.u8(0..5);
    if pick >= 3 {
        return;
    }
    let mut occupied = page.cells.clone();
    for q in &page.p {
        let (x, y) = cell(q.p);
        occupied[(y * CW + x) as usize] = WALL
    }
    let free = |x: i32, y: i32| occupied[(y * CW + x) as usize] == AIR;
    let solid = |x: i32, y: i32| page.cells[(y * CW + x) as usize] != AIR;
    for _ in 0..28 {
        let x = rng.i32(9..CW - 9);
        if pick == 2 {
            for y in 1..CH - 39 {
                if solid(x, y)
                    && (1..15).all(|dy| free(x, y + dy))
                    && (15..35).all(|dy| (-5..=5).all(|dx| free(x + dx, y + dy)))
                {
                    let anchor = center((x, y)) + offset;
                    let length = rng.i32(16..24) as f32;
                    Prop::weight(anchor, length).spawn(w, anchor + V::Y * length - HOOK);
                    return;
                }
            }
        } else {
            for y in (14..CH).rev() {
                if (-3..=3).any(|dx| solid(x + dx, y))
                    && (-5..5).all(|dx| (1..=12).all(|dy| free(x + dx, y - dy)))
                {
                    let (prop, r) = if pick == 0 {
                        (Prop::Crate, 5.)
                    } else {
                        (Prop::Keg { armed: false }, 4.)
                    };
                    prop.spawn(w, offset + xy((x, y)) - V::Y * r);
                    return;
                }
            }
        }
    }
}
