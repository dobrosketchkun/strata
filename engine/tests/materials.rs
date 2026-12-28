use serde_json::{json, Value};
use strata_engine::{
    blueprint::Blueprint,
    fluid::{Particle, Solver},
    materials::{self, Registry, DEFAULT_JSON},
    v, Kind, World,
};

#[test]
fn pack_without_rust_variants_drives_the_solver_and_workshop() {
    let mut file: Value = serde_json::from_str(DEFAULT_JSON).unwrap();
    // Exercise the final bit of the mask as well as names above the old 32-bit limit.
    for i in 0..30 {
        file["materials"].as_array_mut().unwrap().push(json!({
            "id": format!("Dust{i}"), "name": format!("Dust {i}"), "color":"ddaa66",
            "phase":"grain", "mass":2.0, "drag":0.5, "gravity":-1.0
        }));
    }
    file["reactions"].as_array_mut().unwrap().extend([
        json!({"from":"Dust29","near":"Dust28","into":"DreamMist"}),
        json!({"from":"Dust28","near":"DreamMist","into":"Water"}),
    ]);
    materials::install(&file.to_string()).unwrap();
    let pack = materials::registry();
    assert_eq!(pack.materials().len(), 63);
    let a = pack.get("Dust29").unwrap();
    let b = pack.get("Dust28").unwrap();
    let mist = pack.get("DreamMist").unwrap();
    let mut w = World::new((64, 64), 37);
    w.add(v(26., 25.), a);
    w.advance(None);
    assert!(w.p[0].vel.y < 0.);
    w.add(v(27., 25.), b);
    let blueprint = Blueprint::scene(&w, None).unwrap().encode().unwrap();
    assert!(std::str::from_utf8(&blueprint)
        .unwrap()
        .contains("Dust29:Grain"));
    let mut w = Blueprint::decode(&blueprint).unwrap().instantiate();
    assert_eq!(w.p[0].kind, a);
    let mut solver = Solver::new(w.size, false);
    solver.react(&mut w.p, 1);
    assert_eq!((w.p[0].kind, w.p[1].kind), (mist, b));
    assert!((3.0..=6.0).contains(&w.p[0].life));
    solver.react(&mut w.p, 2);
    assert_eq!(w.p[1].kind, Kind::Water);
    w.p[0].life = 0.001;
    w.advance(None);
    assert_eq!(w.p[0].kind, pack.get("StarSalt").unwrap());
    assert!((0.0..=0.06).contains(&w.p[0].life));
    let mut p = [
        Particle::new(v(10., 10.), a, 0.),
        Particle::new(v(19., 10.), b, 0.),
    ];
    solver.react(&mut p, 3);
    assert_eq!(p[0].kind, a);
    assert!(materials::install(DEFAULT_JSON).is_err());
}

#[test]
fn reject_bad_physics_duplicates_and_unknown_recipe_ids() {
    let mut file: Value = serde_json::from_str(DEFAULT_JSON).unwrap();
    let first = file["materials"][0].clone();
    for (field, value) in [
        ("mass", json!(0)),
        ("phase", json!("gas")),
        ("color", json!("eezz33")),
        ("heated", json!({"after":0.1,"into":"Missing"})),
        ("id", json!("Sand")),
        ("typo", json!(0)),
        ("lifetime", json!([3, 1])),
    ] {
        file["materials"][0] = first.clone();
        file["materials"][0][field] = value;
        assert!(Registry::parse(&file.to_string()).is_err(), "{field}");
    }
    file["materials"][0] = first;
    file["reactions"][0]["near"] = json!("Unobtainium");
    assert!(Registry::parse(&file.to_string()).is_err());
}
