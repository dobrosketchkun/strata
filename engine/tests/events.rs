use strata_engine::{
    blueprint::{Area, Blueprint},
    solids::{Piece, Pose},
    v, Command, Event, Fuel, Kind, ObjectId, Tool, World,
};

fn block(w: &mut World, x: i32) -> ObjectId {
    let piece = Piece::new(
        (x..x + 20)
            .flat_map(|i| (20..26).map(move |j| (i, j)))
            .collect(),
        false,
    );
    let pos = piece.origin;
    let id = piece.id();
    w.rigid.insert(
        piece,
        Pose {
            pos,
            ..Default::default()
        },
    );
    id
}

#[test]
fn object_lifetime_and_tick_batches() {
    let mut w = World::new((100, 80), 7);
    let id = block(&mut w, 10);
    w.advance(None);
    assert_eq!(w.events(), &[Event::Created { id }]);
    let point = w.pose(id).unwrap().pos;
    assert!(w.apply(Command::Impulse {
        id,
        point,
        impulse: v(500., 0.)
    }));
    w.advance(None);
    assert!(w.events().is_empty());
    assert!(w.pose(id).unwrap().vel.x > 0.);

    // A miss inside the broad phase may rebuild the collider.
    w.cut(v(20., 17.), 2., Tool::Erase);
    w.advance(None);
    assert!(w.events().is_empty());
    let h = w.rigid.handle(id).unwrap();
    let pose = w.rigid.pose(h);
    let b = w.rigid.suspend(h);
    assert!(w.pose(id).is_none());
    assert!(!w.apply(Command::Remove(id)));
    w.rigid.resume(b, pose);
    w.advance(None);
    assert!(w.events().is_empty());
    assert!(w.apply(Command::Remove(id)));
    assert!(!w.apply(Command::Remove(id)));
    let replacement = block(&mut w, 10);
    assert_ne!(replacement, id);
    w.advance(None);
    assert_eq!(
        w.events(),
        &[Event::Removed { id }, Event::Created { id: replacement }]
    );
    assert!(!w.apply(Command::Remove(id)));
}

#[test]
fn fracture_retires_parent_and_lists_live_children() {
    let mut w = World::new((100, 80), 7);
    let id = block(&mut w, 10);
    w.cut(v(20., 23.), 4., Tool::Erase);
    w.advance(None);
    let children = w
        .events()
        .iter()
        .find_map(|e| match e {
            Event::Fractured {
                id: parent,
                fragments,
                ..
            } if *parent == id => Some(fragments),
            _ => None,
        })
        .unwrap();
    assert_eq!(children.len(), 2);
    assert!(children.iter().all(|&c| w.pose(c).is_some()));
    assert!(w.pose(id).is_none());
    assert!(w.events().contains(&Event::Removed { id }));
}

#[test]
fn ignition_only_on_transition() {
    let mut w = World::new((80, 70), 7);
    w.add(v(20., 20.), Kind::Oil);
    w.p[0].exposure = 0.45;
    w.advance(None);
    assert!(matches!(
        w.events(),
        [Event::Ignited {
            fuel: Fuel::Particle(Kind::Oil),
            ..
        }]
    ));
    w.advance(None);
    assert!(w.events().is_empty());
}

#[test]
fn move_preserves_external_references_and_copies_are_local() {
    let mut w = World::new((160, 100), 7);
    let switch = block(&mut w, 10);
    let target = block(&mut w, 50);
    let h = w.rigid.handle(switch).unwrap();
    w.rigid.parts.get_mut(&h).unwrap().target = Some(target);
    let src = Area::between((50, 20), (69, 25));
    let mut bp = Blueprint::capture(&w, src).unwrap();
    bp.rotate();
    bp.place(&mut w, (70, 50), Some(src)).unwrap();
    assert_eq!(w.pose(target).unwrap().pos, v(73., 60.));
    assert_eq!(w.rigid.parts[&h].target, Some(target));
    let single = Blueprint::capture(&w, Area::between((10, 20), (29, 25))).unwrap();
    let copy = single.instantiate();
    assert!(copy.rigid.parts.values().next().unwrap().target.is_none());
    w.advance(None);
    assert_eq!(w.events().len(), 2);
}
