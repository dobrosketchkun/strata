use super::*;

const TYPES: [&str; 7] = [
    "emit",
    "guard",
    "heal",
    "projectile",
    "jet",
    "strike",
    "boost",
];
const TRIGGERS: [&str; 5] = ["interval", "blast", "kill", "hurt", "enter"];

fn default_effect(name: &str) -> Value {
    match name {
        "projectile" => {
            json!({"type":"projectile","material":"Fire","count":20,"speed":140,"gravity":40,"life":90,"radius":6,"damage":15})
        }
        "jet" => json!({"type":"jet","material":"Frost","count":14,"speed":100}),
        "strike" => json!({"type":"strike","radius":7}),
        "emit" => json!({"type":"emit","material":"Glow","count":14,"x":0,"y":-9,"vx":0,"vy":-32}),
        "guard" => json!({"type":"guard","ticks":45}),
        "heal" => json!({"type":"heal","amount":12}),
        "boost" => json!({"type":"boost","x":0,"y":-105}),
        _ => unreachable!(),
    }
}

pub(super) fn preset(event: bool, id: &str) -> Value {
    let (trigger, cooldown, effects) = match (event, id) {
        (false, "frost_jet") => ("cast", 5, vec![default_effect("jet")]),
        (false, "ember_drill") => (
            "cast",
            22,
            vec![
                default_effect("strike"),
                json!({"type":"jet","material":"Fire","count":20,"speed":85}),
            ],
        ),
        (false, "vault") => (
            "cast",
            60,
            vec![
                default_effect("boost"),
                default_effect("emit"),
                default_effect("guard"),
            ],
        ),
        (true, "harvest") => (
            "kill",
            1,
            vec![default_effect("heal"), default_effect("emit")],
        ),
        (true, "cave_dust") => (
            "blast",
            2,
            vec![json!({"type":"emit","material":"Sand","count":11,"x":0,"y":-23,"vx":0,"vy":28})],
        ),
        (true, "snowfall") => (
            "interval",
            5,
            vec![json!({"type":"emit","material":"Snow","count":5,"x":0,"y":-32,"vx":-6,"vy":9})],
        ),
        (true, _) => ("interval", 45, vec![default_effect("emit")]),
        _ => ("cast", 30, vec![default_effect("projectile")]),
    };
    json!({"trigger":trigger,"cooldown":cooldown,"effects":effects})
}

impl State {
    pub(super) fn effects(&mut self, m: V, item: &mut Value, has_script: bool) {
        let id = item["script"].as_str().unwrap();
        frame(Rect::new(844., 76., 414., 666.));
        if button(
            Rect::new(RIGHT, 89., 282., 38.),
            item["name"].as_str().unwrap(),
            false,
            m,
        ) {
            self.input("name", item);
        }
        if button(Rect::new(1146., 89., 98., 38.), "Edit hint", false, m) {
            self.input("hint", item)
        }
        fit(
            &format!("ID    /    {id}"),
            Rect::new(RIGHT, 131., WIDTH, 27.),
            15,
            DIM,
        );
        if item["visual"].is_null() {
            text("Rhai script", RIGHT, 197., 22, LIGHT);
            fit_hint("This entry runs a function from expedition.rhai. Try it in the range or start a visual version.",Rect::new(RIGHT,238.,WIDTH,64.));
            if button(
                Rect::new(RIGHT, 326., WIDTH, 42.),
                "Use visual preset",
                true,
                m,
            ) {
                item["visual"] = preset(self.role == 1, id);
                self.effect = 0;
            }
            fit_hint("A preset replaces scripted behavior for this entry. The original function stays in the script file.",Rect::new(RIGHT,388.,WIDTH,64.));
            return;
        }
        let visual = &mut item["visual"];
        let event = self.role == 1;
        if event {
            let triggers = TRIGGERS.map(String::from);
            if let Some(t) = option(
                m,
                167.,
                "Trigger",
                visual["trigger"].as_str().unwrap(),
                &triggers,
            ) {
                visual["trigger"] = json!(t)
            }
        } else {
            text("Trigger", RIGHT, 175., 17, DIM);
            fit(
                "Cast toward pointer",
                Rect::new(RIGHT + 124., 167., WIDTH - 124., 33.),
                17,
                TEAL,
            )
        }
        self.stat(m, 211., "Cooldown", visual, "cooldown", (1., 3600., 1.));
        panel(Rect::new(RIGHT, 257., WIDTH, 1.), LINE);
        let actions = visual["effects"].as_array_mut().unwrap();
        self.effect = self.effect.min(actions.len() - 1);
        let n = actions.len();
        let action = &mut actions[self.effect];
        let types = TYPES[..if event { 3 } else { 7 }]
            .iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>();
        if let Some(kind) = option(m, 274., "Effect", action["type"].as_str().unwrap(), &types) {
            let prev = action["material"].clone();
            *action = default_effect(&kind);
            if !action["material"].is_null() && !prev.is_null() {
                action["material"] = prev
            }
        }
        let mut y = 320.;
        if let Some(mat) = action["material"].as_str() {
            let reg = engine::materials::registry();
            let info = &reg.materials()[reg.get(mat).unwrap() as usize];
            text("Material", RIGHT, y + 8., 17, DIM);
            if button(
                Rect::new(RIGHT + 124., y, WIDTH - 124., 34.),
                &info.name,
                false,
                m,
            ) {
                self.dialog = Some(Dialog::Material(false))
            }
            panel(Rect::new(RIGHT + 134., y + 9., 16., 16.), info.color);
            y += 42.;
        }
        let projectile = action["type"] == "projectile";
        for (key, label, lo, hi) in [
            (
                "speed",
                "Speed",
                if projectile { 1. } else { -120. },
                if projectile { 240. } else { 120. },
            ),
            ("gravity", "Gravity", -160., 160.),
            ("damage", "Hit damage", 0., 100.),
            (
                "radius",
                "Blast size",
                if projectile { 0. } else { 1. },
                20.,
            ),
            ("count", "Particles", 1., 32.),
            ("life", "Fuse ticks", 1., 300.),
            (
                "x",
                if action["type"] == "boost" {
                    "Speed X"
                } else {
                    "Offset X"
                },
                -48.,
                48.,
            ),
            (
                "y",
                if action["type"] == "boost" {
                    "Speed Y"
                } else {
                    "Offset Y"
                },
                -48.,
                48.,
            ),
            ("vx", "Speed X", -120., 120.),
            ("vy", "Speed Y", -120., 120.),
            ("amount", "Health", 1., 100.),
            ("ticks", "Guard ticks", 1., 300.),
        ] {
            if !action[key].is_null() {
                let (lo, hi) = if action["type"] == "boost" {
                    (-120., 120.)
                } else {
                    (lo, hi)
                };
                self.stat(m, y, label, action, key, (lo, hi, 1.));
                y += 42.
            }
        }
        for (i, (label, on)) in [
            ("Earlier", self.effect > 0),
            ("Later", self.effect + 1 < n),
            ("Remove", n > 1),
        ]
        .into_iter()
        .enumerate()
        {
            let r = Rect::new(RIGHT + i as f32 * 131., 625., 126., 35.);
            if face(r, false, m) && on {
                if i == 2 {
                    actions.remove(self.effect);
                    self.effect = self.effect.min(n - 2)
                } else {
                    let next = step(self.effect, if i == 0 { -1 } else { 1 }, n);
                    actions.swap(next, self.effect);
                    self.effect = next;
                }
            }
            fit(label, r, 17, if on { LIGHT } else { DIM });
        }
        if has_script {
            if button(
                Rect::new(RIGHT, 682., WIDTH, 37.),
                "Restore Rhai function",
                false,
                m,
            ) {
                item.as_object_mut().unwrap().remove("visual");
                self.effect = 0
            }
        } else {
            fit_hint("One second is 60 ticks. Set blast size to zero for a projectile that delivers material without a blast.",Rect::new(RIGHT,672.,WIDTH,58.));
        }
    }
    pub(super) fn stack(&mut self, m: V, item: &mut Value) {
        text("Effects", 33., 436., 19, LIGHT);
        let Some(actions) = item
            .pointer_mut("/visual/effects")
            .and_then(Value::as_array_mut)
        else {
            fit_hint("This entry uses Rhai.", Rect::new(32., 484., 178., 49.));
            return;
        };
        for (i, action) in actions.iter().enumerate() {
            let label = format!("{}    {}", i + 1, action["type"].as_str().unwrap());
            if button(
                Rect::new(32., 471. + i as f32 * 48., 178., 41.),
                &label,
                self.effect == i,
                m,
            ) {
                self.effect = i
            }
        }
        if actions.len() < 4 && button(Rect::new(32., 678., 178., 40.), "Add effect", false, m) {
            self.effect = actions.len();
            actions.push(default_effect("emit"));
        }
    }
}
