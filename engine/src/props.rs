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
