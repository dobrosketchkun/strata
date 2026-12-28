use crate::{
    solids::{Handle, Piece, Pose},
    world::World,
    *,
};

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct Chain {
    pub anchor: V,
    pub length: f32,
    pub links: u8,
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub enum Prop {
    Crate,
    Keg { armed: bool },
    Weight(Option<Chain>),
    Capsule(Capsule),
}

/// A sealed charge. The contents and trigger travel with the rigid body.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Capsule {
    pub material: Kind,
    pub count: u16,
    pub kick: u8,
    pub impact: u8,
    pub blast: u8,
    #[serde(default)]
    pub armed: bool,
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
        self.trigger().is_some()
    }
    pub fn trigger(self) -> Option<f32> {
        match self {
            Self::Keg { armed: true } => Some(8.),
            Self::Capsule(c) if c.armed => Some(c.impact as f32),
            _ => None,
        }
    }
    pub fn valid(self) -> bool {
        match self {
            Self::Capsule(c) => {
                (1..=256).contains(&c.count)
                    && (1..=125).contains(&c.kick)
                    && (1..=120).contains(&c.impact)
                    && c.blast <= 32
            }
            Self::Weight(Some(c)) => {
                c.anchor.is_finite()
                    && (1..=3).contains(&c.links)
                    && (0.1..=2000.).contains(&c.length)
            }
            _ => true,
        }
    }
    pub fn map_anchor(&mut self, f: impl FnOnce(V) -> V) {
        if let Self::Weight(Some(c)) = self {
            c.anchor = f(c.anchor);
        }
    }
    pub fn spawn(self, w: &mut World, pos: V) -> Handle {
        let n = match self {
            Self::Crate => 10,
            Self::Keg { .. } => 8,
            Self::Weight(_) | Self::Capsule(_) => 9,
        };
        let cells = (0..n)
            .flat_map(|x| (0..n).map(move |y| (x, y)))
            .filter(|&(x, y)| match self {
                Self::Crate => true,
                Self::Keg { .. } => !(x == 0 || x == 7) || (1..7).contains(&y),
                Self::Weight(_) => (x - 4) * (x - 4) + (y - 4) * (y - 4) <= 20,
                Self::Capsule(_) => (1..8).contains(&y) || (2..7).contains(&x),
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
