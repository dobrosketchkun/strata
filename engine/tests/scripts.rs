use strata_engine::{
    blueprint::{Area, Blueprint},
    props::Prop,
    script::{Instance, Program},
    *,
};

fn example(name: &str) -> World {
    let mut w = World::new((120, 100), 3);
    let h = Prop::Crate.spawn(&mut w, v(40., 40.));
    w.rigid.parts.get_mut(&h).unwrap().script = Some(Instance::new(name).unwrap());
    w
}
fn instance(w: &World) -> &Instance {
    w.rigid
        .parts
        .values()
        .next()
        .unwrap()
        .script
        .as_ref()
        .unwrap()
}

#[test]
fn budget_errors_discard_actions_and_state() {
    for bad in [
        "while true {}",
        "sleep(0);",
        "this.emit(\"Missing\",1,0,10,0,0);",
        "this.blast(500);",
        "this.timer = -1;",
        "this = 4;",
        "for i in 0..6 { this.remove(); }",
    ] {
        let script = format!("fn broken() {{ this.state = 5; this.remove(); {bad} }}");
        let program = Program::compile(&script).unwrap();
        let mut w = example("broken");
        w.advance(None);
        program.step(&mut w, None);
        let s = instance(&w);
        assert!(s.fault.is_some(), "{bad}");
        assert_eq!((s.state, s.age), (0, 0));
    }
}

#[test]
fn copies_keep_independent_timers_and_rotate_emission() {
    let script = Program::compile(
        r#"fn pulse(){
        if this.kicked {this.timer=5; this.state=1;}
        if this.timer==1 { this.emit("Sand",1,0,-12,0,-48); }
    }"#,
    )
    .unwrap();
    let mut w = example("pulse");
    let h = *w.rigid.parts.keys().next().unwrap();
    w.rigid.kick(h, V::X, v(40., 40.));
    script.step(&mut w, None);
    assert_eq!(instance(&w).timer, 5);
    let mut bp = Blueprint::capture(
        &w,
        Area {
            origin: (20, 20),
            size: (40, 40),
        },
    )
    .unwrap();
    bp.rotate();
    let bp = Blueprint::decode(&bp.encode().unwrap()).unwrap();
    let mut w = World::new((120, 100), 37);
    bp.place(&mut w, (10, 10), None).unwrap();
    let h = *w.rigid.parts.keys().next().unwrap();
    bp.place(&mut w, (60, 10), None).unwrap();
    w.rigid.kick(h, V::X, v(30., 30.));
    for _ in 0..4 {
        w.advance(None);
        script.step(&mut w, None);
    }
    assert_eq!(w.p.len(), 1);
    assert_eq!(w.p[0].kind, Kind::Sand);
    assert!(w.p[0].p.x > 90. && w.p[0].vel.x > 45.);
}

#[test]
fn player_and_water_inputs_are_local() {
    let program = Program::compile(
        r#"fn sense() {
        if this.player >= 0 && this.player < 20 && this.near("Water") {
            this.state += 1;
        }
    }"#,
    )
    .unwrap();
    let mut w = example("sense");
    w.add(v(48., 40.), Kind::Water);
    for player in [None, Some(v(90., 90.)), Some(v(45., 45.))] {
        w.advance(None);
        program.step(&mut w, player);
    }
    assert_eq!(instance(&w).state, 1);
    assert_eq!(instance(&w).age, 3);
}
