//! A host reads the completed tick's events and sends commands using stable IDs.
//! Local positions use the simulation window at the time of the event.
use crate::{fluid::Kind, solids::Pose, World, V};
use std::sync::atomic::{AtomicU64, Ordering};

/// Process-local identity. Independent of Rapier handles and never serialized.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ObjectId(u64);

impl ObjectId {
    pub(crate) fn fresh() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fuel {
    Timber,
    Particle(Kind),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Created {
        id: ObjectId,
    },
    /// Strongest closing contact for a newly touching collider pair, in pixels/s.
    /// A missing second object denotes the environment, including the player.
    Collision {
        a: ObjectId,
        b: Option<ObjectId>,
        point: V,
        speed: f32,
    },
    Ignited {
        object: Option<ObjectId>,
        fuel: Fuel,
        point: V,
    },
    Blast {
        point: V,
        radius: f32,
    },
    Fractured {
        id: ObjectId,
        point: V,
        fragments: Vec<ObjectId>,
    },
    Removed {
        id: ObjectId,
    },
    AxleReleased {
        id: ObjectId,
    },
}

/// Apply commands after reading the tick. Stale and unloaded IDs are safe no-ops.
#[derive(Debug, Clone, Copy)]
pub enum Command {
    ReleaseAxle(ObjectId),
    Impulse { id: ObjectId, impulse: V, point: V },
    Remove(ObjectId),
}

impl World {
    /// Read as often as needed until the next advance. Edits and commands between
    /// ticks will be included in the next completed batch.
    pub fn events(&self) -> &[Event] {
        &self.completed
    }

    pub fn pose(&self, id: ObjectId) -> Option<Pose> {
        self.rigid.handle(id).map(|h| self.rigid.pose(h))
    }

    /// True only when the active object accepted the command.
    pub fn apply(&mut self, command: Command) -> bool {
        let id = match command {
            Command::ReleaseAxle(id) | Command::Impulse { id, .. } | Command::Remove(id) => id,
        };
        let Some(h) = self.rigid.handle(id) else {
            return false;
        };
        match command {
            Command::ReleaseAxle(_) => self.rigid.release_axle(h),
            Command::Impulse { impulse, point, .. } => {
                if !impulse.is_finite() || !point.is_finite() {
                    return false;
                }
                self.rigid.impulse(h, impulse, point);
                true
            }
            Command::Remove(_) => {
                self.rigid.remove(h);
                true
            }
        }
    }
}
