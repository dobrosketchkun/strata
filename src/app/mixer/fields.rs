use super::*;

fn remove(v: &mut Value, k: &str) {
    v.as_object_mut().unwrap().remove(k);
}
fn field(m: V, y: f32, label: &str, value: &str) -> bool {
    text(label, RIGHT, y + 8., 17, DIM);
    button(
        Rect::new(RIGHT + 124., y, WIDTH - 124., 34.),
        value,
        false,
        m,
    )
}
fn transition(v: &Value) -> &'static str {
    if v["heat"].as_f64().unwrap_or(0.) > 0. {
        "quenched"
    } else {
        "heated"
    }
}
impl State {
    pub(super) fn fields(&mut self, m: V, d: &mut Draft) -> Result<(), String> {
        frame(Rect::new(840., 76., 420., 666.));
        let mut doc = d.doc().clone();
        let item = &mut doc["materials"][self.selected];
        let id = item["id"].as_str().unwrap();
        let info = &d.pack().materials()[d.pack().get(id).unwrap() as usize];
        panel(Rect::new(RIGHT, 94., 39., 39.), info.color);
        text(&info.name, RIGHT + 53., 88., 22, LIGHT);
        fit(
            &format!("{id}  /  {:?}", info.phase),
            Rect::new(RIGHT + 48., 114., 255., 23.),
            15,
            DIM,
        );
        if button(Rect::new(1164., 95., 80., 35.), "Copy", false, m) {
            self.create(d, "copy")
        }
        tabs(
            m,
            Rect::new(RIGHT, 151., WIDTH, 36.),
            &["Physics", "Heat / life", "Reactions", "Looks"],
            &mut self.tab,
        );
        match self.tab {
            0 => {
                self.stat(m, 210., "Mass", item, "mass", (0.1, 20., 0.01));
                self.stat(m, 258., "Drag", item, "drag", (0., 40., 0.01));
                if item["phase"] == "gas" {
                    self.stat(m, 306., "Rise", item, "rise", (-160., 160., 0.1));
                } else {
                    if let Some(n) = self.number(
                        m,
                        306.,
                        "Gravity",
                        item["gravity"].as_f64().unwrap_or(1.),
                        (-3., 3., 0.01),
                    ) {
                        item["gravity"] = n
                    }
                    self.stat(m, 354., "Viscosity", item, "viscosity", (0., 80., 0.1));
                    if item["phase"] == "grain" {
                        self.stat(m, 402., "Cohesion", item, "cohesion", (0., 200., 0.1))
                    }
                }
                panel(Rect::new(RIGHT, 459., WIDTH, 1.), LINE);
                toggle(m, 482., "Wet", item, "wet");
                toggle(m, 530., "Fuel", item, "fuel");
                fit_hint(
                    "Wet materials cool hot particles. Fuel helps fire spread.",
                    Rect::new(RIGHT, 584., WIDTH, 48.),
                );
            }
            1 => self.thermal(m, item),
            2 => self.rules(m, &mut doc, d),
            _ => {
                if field(m, 206., "Name", &info.name) {
                    self.ask("Display name (up to 14 characters)", "name", &info.name, 14)
                }
                if field(m, 249., "Hint", "Edit Lab hint") {
                    self.ask("Lab hint (up to 96 characters)", "hint", &info.hint, 96)
                }
                tabs(
                    m,
                    Rect::new(RIGHT, 314., WIDTH, 34.),
                    &["Particle color", "Glow"],
                    &mut self.channel,
                );
                let key = ["color", "glow"][self.channel];
                let mut rgb = [info.color, info.glow][self.channel].to_be_bytes();
                panel(Rect::new(RIGHT, 362., 180., 40.), u32::from_be_bytes(rgb));
                if button(
                    Rect::new(RIGHT + 190., 362., 198., 40.),
                    &format!("#{:06X}", u32::from_be_bytes(rgb)),
                    false,
                    m,
                ) {
                    self.ask(
                        "Six hex digits",
                        key,
                        &format!("{:06x}", u32::from_be_bytes(rgb)),
                        6,
                    )
                }
                for (i, label) in ["Red", "Green", "Blue"].iter().enumerate() {
                    if let Some(n) = self.number(
                        m,
                        426. + i as f32 * 48.,
                        label,
                        rgb[i + 1] as f64,
                        (0., 255., 1.),
                    ) {
                        rgb[i + 1] = n.as_u64().unwrap() as u8;
                        item[key] = json!(format!("{:06x}", u32::from_be_bytes(rgb)));
                    }
                }
                if self.channel == 1
                    && button(Rect::new(RIGHT, 588., WIDTH, 36.), "Reset glow", false, m)
                {
                    remove(item, "glow")
                }
            }
        }
        panel(Rect::new(RIGHT, 653., WIDTH, 1.), LINE);
        fit_hint(
            if info.hint.is_empty() {
                "Edit the Lab hint under Looks."
            } else {
                &info.hint
            },
            Rect::new(RIGHT, 664., WIDTH, 64.),
        );
        d.edit(doc)
    }
    fn thermal(&mut self, m: V, item: &mut Value) {
        let before = transition(item);
        self.stat(m, 210., "Heat", item, "heat", (0., 8., 0.01));
        let key = transition(item);
        if key != before && !item[before].is_null() {
            item[key] = item[before].take();
            remove(item, before)
        }
        let into = item[key]["into"].as_str().unwrap_or("None");
        if field(
            m,
            259.,
            if key == "heated" {
                "When hot"
            } else {
                "Cooled into"
            },
            into,
        ) {
            self.dialog = Some(Dialog::Pick(Pick::Thermal(key)))
        }
        if !item[key].is_null() {
            self.stat(
                m,
                307.,
                "Threshold",
                &mut item[key],
                "after",
                (0.01, 600., 0.01),
            )
        }
        fit_hint("Crossing zero heat switches between heating and cooling. Threshold measures accumulated exposure.",Rect::new(RIGHT,347.,WIDTH,52.));
        panel(Rect::new(RIGHT, 412., WIDTH, 1.), LINE);
        if item["phase"] == "grain" {
            text("Grains have no expiry timer.", RIGHT, 441., 17, DIM);
            return;
        }
        let fixed = matches!(
            item["id"].as_str(),
            Some("Fire" | "Burning" | "Smoke" | "Steam")
        );
        let timed = !item["lifetime"].is_null();
        if fixed {
            text("Lifetime required", RIGHT, 440., 17, TEAL)
        } else if field(
            m,
            430.,
            "Lifetime",
            if timed { "Timed" } else { "Unlimited" },
        ) {
            if timed {
                remove(item, "lifetime");
                remove(item, "decay")
            } else {
                item["lifetime"] = json!([2, 4])
            }
        }
        if let Some(life) = item["lifetime"].as_array_mut() {
            for (i, label) in ["Min sec", "Max sec"].into_iter().enumerate() {
                if let Some(n) = self.number(
                    m,
                    480. + i as f32 * 47.,
                    label,
                    life[i].as_f64().unwrap(),
                    (0.05, 1000., 0.01),
                ) {
                    life[i] = n;
                    if life[0].as_f64() > life[1].as_f64() {
                        life[1 - i] = life[i].clone()
                    }
                }
            }
            if field(
                m,
                578.,
                "Expires into",
                item["decay"].as_str().unwrap_or("Air"),
            ) {
                self.dialog = Some(Dialog::Pick(Pick::Decay))
            }
        }
    }
    fn rules(&mut self, m: V, doc: &mut Value, d: &Draft) {
        let id = doc["materials"][self.selected]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let rules = doc["reactions"].as_array_mut().unwrap();
        let ids: Vec<_> = rules
            .iter()
            .enumerate()
            .filter_map(|(i, r)| (r["from"] == id).then_some(i))
            .collect();
        let count = ids.len();
        self.rule = self.rule.min(count.saturating_sub(1));
        let delta = cycle(
            m,
            Rect::new(RIGHT, 210., 242., 35.),
            &if count == 0 {
                "No rules".into()
            } else {
                format!("Rule {} / {count}", self.rule + 1)
            },
        );
        self.rule = step(self.rule, delta, count);
        if button(Rect::new(1108., 210., 136., 35.), "Add rule", true, m) {
            let product = if id == "Water" { "Steam" } else { "Water" };
            rules.push(json!({"from":id,"near":self.b,"into":product}));
            self.rule = count;
            return;
        }
        if count == 0 {
            fit_hint(
                "Add a rule to turn A into a product when it touches B.",
                Rect::new(RIGHT, 286., WIDTH, 60.),
            );
            return;
        }
        let index = ids[self.rule];
        let rule = &mut rules[index];
        let near = rule["near"].as_str().unwrap();
        let into = rule["into"].as_str().unwrap();
        if field(m, 268., "Touches", near) {
            self.dialog = Some(Dialog::Pick(Pick::Near(index)))
        }
        if field(m, 313., "Turns into", into) {
            self.dialog = Some(Dialog::Pick(Pick::Into(index)))
        }
        if button(
            Rect::new(RIGHT, 366., WIDTH, 36.),
            "Test this contact",
            true,
            m,
        ) {
            self.b = if near == "$hot" {
                d.pack()
                    .materials()
                    .iter()
                    .find(|t| d.pack().properties(t.kind).heat > 0.)
                    .map_or("Fire", |t| &t.id)
            } else {
                near
            }
            .into();
            self.remix = true;
        }
        if let Some(n) = self.number(
            m,
            424.,
            "Every",
            rule["every"].as_f64().unwrap_or(1.),
            (1., 10000., 1.),
        ) {
            rule["every"] = n
        }
        let tags = (0..=8)
            .map(|t| {
                if t == 0 {
                    "Any".into()
                } else {
                    (t - 1).to_string()
                }
            })
            .collect::<Vec<_>>();
        let tag = rule["tag"].as_u64().map_or(0, |n| n as usize + 1);
        if let Some(n) = option(m, 468., "Only tag", &tags[tag], &tags) {
            if n == "Any" {
                remove(rule, "tag")
            } else {
                rule["tag"] = json!(n.parse::<u8>().unwrap())
            }
        }
        for (i, s) in ["Earlier", "Later", "Delete"].iter().enumerate() {
            let r = Rect::new(RIGHT + i as f32 * 131., 523., 126., 35.);
            let can = match i {
                0 => self.rule > 0,
                1 => self.rule + 1 < count,
                _ => true,
            };
            if face(r, false, m) && can {
                if i == 2 {
                    rules.remove(index);
                } else {
                    self.rule = step(self.rule, if i == 0 { -1 } else { 1 }, count);
                    rules.swap(index, ids[self.rule]);
                }
            }
            fit(s, r, 17, if can { LIGHT } else { DIM });
        }
        fit_hint("First matching rule wins. Only A changes. Every sets the interval in contact checks. Poured particles have tag 0.",Rect::new(RIGHT,575.,WIDTH,64.));
    }
}
