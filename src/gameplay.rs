//! Desktop gameplay rules. A link releases its target's axle on a hard impact.
//! Neither the solver nor the scene needs to know which part acts as a gate.
use crate::{
    engine::{Command, Event},
    world::World,
    V,
};

const RELEASE_SPEED: f32 = 24.;

pub fn fault(w: &World) -> Option<String> {
    w.rigid.parts.values().find_map(|b| {
        let script = b.script.as_ref()?;
        let msg = script.fault.as_ref()?.lines().next()?;
        Some(format!(
            "{} stopped   /   {}",
            script.name,
            msg.chars().take(48).collect::<String>()
        ))
    })
}

pub fn advance(w: &mut World, player: Option<(V, V)>) {
    advance_with(w, player, crate::entities::catalog())
}
pub(crate) fn advance_with(
    w: &mut World,
    player: Option<(V, V)>,
    catalog: &crate::entities::Catalog,
) {
    w.advance(player);
    let mut releases = Vec::new();
    for event in w.events() {
        if let Event::Collision { a, b, speed, .. } = *event {
            if speed < RELEASE_SPEED {
                continue;
            }
            for id in [Some(a), b].into_iter().flatten() {
                let Some(h) = w.rigid.handle(id) else {
                    continue;
                };
                let piece = &w.rigid.parts[&h];
                if piece.script.is_some() {
                    continue;
                }
                if let Some(target) = piece.target {
                    releases.push(target);
                }
            }
        }
    }
    for id in releases {
        w.apply(Command::ReleaseAxle(id));
    }
    catalog.scripts().step(w, player.map(|(p, _)| p));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        engine::{blueprint::Blueprint, ObjectId},
        scenes::scene,
    };

    fn pair(w: &World) -> (ObjectId, ObjectId) {
        w.rigid
            .parts
            .values()
            .find_map(|b| b.target.map(|t| (b.id(), t)))
            .unwrap()
    }

    #[test]
    fn impact_sluice_needs_a_real_hit() {
        for drop_weight in [false, true] {
            let mut w = scene(19);
            let (_, gate) = pair(&w);
            if !drop_weight {
                let weight = w.rigid.parts.values().find(|b| b.stone).unwrap().id();
                assert!(w.apply(Command::Remove(weight)));
            }
            let mut releases = 0;
            for _ in 1..=240 {
                advance(&mut w, None);
                for e in w.events() {
                    if let Event::AxleReleased { id } = *e {
                        assert_eq!(id, gate);
                        releases += 1;
                    }
                }
            }
            let drained = w.p.iter().filter(|p| p.p.y > 100.).count();
            assert_eq!(releases, usize::from(drop_weight));
            if drop_weight {
                assert!(drained > 2000)
            } else {
                assert_eq!(drained, 0)
            }
        }
    }

    #[test]
    fn saved_link_acts_only_on_its_own_copy() {
        let bp = Blueprint::scene(&scene(19), None).unwrap();
        let bp = Blueprint::decode(&bp.encode().unwrap()).unwrap();
        let mut w = World::new((640, 180), 37);
        bp.place(&mut w, (0, 0), None).unwrap();
        let (_, first) = pair(&w);
        bp.place(&mut w, (320, 0), None).unwrap();
        let second = w
            .rigid
            .parts
            .values()
            .filter_map(|b| b.target)
            .find(|&id| id != first)
            .unwrap();
        let right_weight = w
            .rigid
            .parts
            .values()
            .find(|b| b.stone && w.pose(b.id()).unwrap().pos.x > 320.)
            .unwrap()
            .id();
        w.apply(Command::Remove(right_weight));
        for _ in 0..90 {
            advance(&mut w, None);
        }
        assert!(w.pose(first).unwrap().pos.y > 92.);
        assert!(w.rigid.parts[&w.rigid.handle(second).unwrap()]
            .pivot
            .is_some());
    }
}
