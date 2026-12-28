use super::*;
pub(super) const MOTIONS: [Motion; 5] = [
    Motion::Idle,
    Motion::Moving,
    Motion::Windup,
    Motion::Attack,
    Motion::Hurt,
];
pub(super) const LABELS: [&str; 5] = ["Idle", "Moving", "Windup", "Attack", "Hurt"];
pub(super) fn variant(doc: &mut Value, index: usize) -> usize {
    let list = doc["creatures"].as_array_mut().unwrap();
    let mut next = list[index].clone();
    let mut n = list.len() + 1;
    while list.iter().any(|v| v["id"] == format!("Variant{n}")) {
        n += 1
    }
    next["id"] = json!(format!("Variant{n}"));
    next["name"] = json!(format!("Variant {n}"));
    list.push(next);
    list.len() - 1
}
pub(super) fn icon(p: &Pack, i: usize, x: f32, y: f32) {
    let mut portrait = Canvas::new((24, 20));
    let def = &p.catalog.creatures[i];
    let mut mob = Monster::spawn(def, V::ZERO);
    mob.animation = (Motion::Idle, 0);
    portrait.draw_actor(&mob, (12, 10), def, &p.art.creatures[&def.skin]);
    for (k, &ink) in portrait.rgb.iter().enumerate() {
        if portrait.ids[k] != 0 {
            panel(
                Rect::new(
                    x - 24. + (k % 24) as f32 * 2.,
                    y - 20. + (k / 24) as f32 * 2.,
                    2.,
                    2.,
                ),
                ink,
            );
        }
    }
}
pub(super) fn portrait(p: &Pack, i: usize, r: Rect, motion: usize, tick: u32) {
    let def = &p.catalog.creatures[i];
    let mut mob = Monster::spawn(def, V::ZERO);
    mob.animation = (MOTIONS[motion], tick);
    let art = &p.art.creatures[&def.skin];
    let mut c = Canvas::new((192, 192));
    c.draw_actor(&mob, (96, 96), def, art);
    // Fit the entire clip once so limb motion cannot change the camera scale.
    let mut span = vec2(8., 6.);
    let mut include = |at: V, rows: &[String]| {
        span = span
            .max(at.abs())
            .max((at + v(rows[0].len() as f32, rows.len() as f32)).abs());
    };
    let body = |rows: &[String]| v(-((rows[0].len() / 2) as f32), -def.skin.half().y);
    include(body(&art.sprite), &art.sprite);
    if let Some(clip) = art
        .animations
        .get(&MOTIONS[motion])
        .or_else(|| art.animations.get(&Motion::Idle))
    {
        for frame in clip {
            let offset = V::from_array(frame.offset.map(|n| n as f32));
            let rows = frame.sprite.as_ref().unwrap_or(&art.sprite);
            include(offset + body(rows), rows);
            if let Some(key) = &frame.layer {
                let l = &art.layers[key];
                include(offset + V::from_array(l.at.map(|n| n as f32)), &l.sprite);
            }
        }
    }
    let s = ((r.w / span.x).min(r.h / span.y) * 0.5)
        .floor()
        .clamp(1., 19.);
    panel(r, 0x0d1825);
    paint_grid(r, 16.);
    let center = r.center().round();
    for (k, &ink) in c.rgb.iter().enumerate() {
        if c.ids[k] == 0 {
            continue;
        }
        let at = center + (v((k % 192) as f32, (k / 192) as f32) - v(96., 96.)) * s;
        panel(Rect::new(at.x, at.y, s, s), ink);
    }
}
pub(super) fn optional(value: &mut Value, key: &str, id: String) {
    if id.is_empty() {
        value.as_object_mut().unwrap().remove(key);
    } else {
        value[key] = json!(id)
    }
}
impl State {
    pub(super) fn actors(&mut self, m: V, p: &Pack, doc: &mut Value) {
        let i = self.actor;
        let def = &p.catalog.creatures[i];
        let c = &mut doc["creatures"][i];
        fit(&def.name, Rect::new(296., 89., 514., 38.), 24, LIGHT);
        portrait(
            p,
            i,
            Rect::new(297., 137., 512., 192.),
            self.motion,
            (get_time() * 60.) as u32,
        );
        tabs(
            m,
            Rect::new(296., 346., 514., 36.),
            &LABELS,
            &mut self.motion,
        );
        panel(Rect::new(296., 396., 514., 1.), LINE);
        let t = self
            .trial
            .get_or_insert_with(|| Trial::new(p, i, true).expect("creature room"));
        if t.show(m, p, Some(i)) {
            self.trial = None
        }
        tabs(
            m,
            Rect::new(RIGHT, 92., WIDTH, 37.),
            &["Profile", "Attack", "Habitat"],
            &mut self.sheet,
        );
        match self.sheet {
            0 => {
                if button(
                    Rect::new(RIGHT, 146., WIDTH, 35.),
                    &format!("Rename    /    {}", def.name),
                    false,
                    m,
                ) {
                    self.ask("Creature name", format!("/creatures/{i}/name"), &def.name);
                }
                let skin = name(&c["skin"]);
                if skin == def.id {
                    fit(
                        &format!("{skin}    /    Original skin"),
                        Rect::new(RIGHT, 189., WIDTH, 32.),
                        17,
                        DIM,
                    );
                } else if let Some(next) = option(
                    m,
                    189.,
                    "Skin",
                    skin,
                    &Species::ALL.map(|s| format!("{s:?}")),
                ) {
                    c["skin"] = json!(next)
                }
                toggle(m, 231., "Flight", c, "flies");
                for (i, (label, key, max)) in [
                    ("Health", "health", 1000.),
                    ("Speed", "speed", 95.),
                    ("Sight", "sight", 180.),
                    ("Range", "range", 180.),
                    ("Heat damage", "hit_heat", 100.),
                ]
                .into_iter()
                .enumerate()
                {
                    self.stat(
                        m,
                        274. + i as f32 * 42.,
                        label,
                        c,
                        key,
                        (if key == "hit_heat" { 0. } else { 1. }, max, 1.),
                    );
                }
                let mut brains = vec![String::new()];
                brains.extend_from_slice(&p.brains);
                if let Some(next) = option(m, 484., "AI script", name(&c["brain"]), &brains) {
                    optional(c, "brain", next)
                }
                let mut ids = materials();
                ids.insert(0, String::new());
                if let Some(next) = option(m, 526., "Remains", name(&c["residue"]), &ids) {
                    if next.is_empty() {
                        c.as_object_mut().unwrap().remove("burst");
                    }
                    optional(c, "residue", next);
                }
                if !c["residue"].is_null() {
                    self.stat(m, 568., "Burst", c, "burst", (0., 100., 1.));
                }
                let tint = name(&c["tint"]);
                if button(
                    Rect::new(RIGHT, 614., WIDTH, 36.),
                    &format!(
                        "Tint    /    {}",
                        if tint.is_empty() {
                            "Use skin palette"
                        } else {
                            tint
                        }
                    ),
                    false,
                    m,
                ) {
                    self.ask(
                        "Tint RGB   /   Clear to use the skin palette",
                        format!("/creatures/{i}/tint"),
                        tint,
                    );
                }
                if let Some(rgb) = def.tint {
                    panel(Rect::new(RIGHT + 10., 623., 18., 18.), rgb)
                }
                fit_hint("Edit the shared skin in Animation. Empty AI uses the built-in movement and attack rules.",Rect::new(RIGHT,660.,WIDTH,65.));
            }
            1 => {
                let mut mode = usize::from(def.ranged());
                tabs(
                    m,
                    Rect::new(RIGHT, 147., WIDTH, 37.),
                    &["Dash", "Volley"],
                    &mut mode,
                );
                if mode != usize::from(def.ranged()) {
                    c["attack"] = if mode == 0 {
                        json!({"type":"dash","speed":65,"ticks":28,"aimed":true})
                    } else {
                        json!({"type":"volley","speed":78,"material":"Frost","lifetime":125,"count":3,"spread":0.12})
                    }
                }
                self.stat(m, 201., "Damage", c, "damage", (0., 100., 1.));
                self.stat(m, 244., "Windup", c, "windup", (1., 300., 1.));
                self.stat(m, 287., "Cooldown", c, "cooldown", (10., 3600., 1.));
                panel(Rect::new(RIGHT, 337., WIDTH, 1.), LINE);
                let a = &mut c["attack"];
                if mode == 1 {
                    if let Some(k) = option(m, 355., "Payload", name(&a["material"]), &materials())
                    {
                        a["material"] = json!(k)
                    }
                    for (i, (label, key, min, max, unit)) in [
                        ("Shot speed", "speed", 1., 200., 1.),
                        ("Lifetime", "lifetime", 1., 600., 1.),
                        ("Shot count", "count", 1., 9., 1.),
                        ("Spread", "spread", 0., 1., 0.01),
                        ("Gravity", "gravity", 0., 200., 1.),
                        ("Recoil", "recoil", 0., 90., 1.),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        self.stat(m, 398. + i as f32 * 43., label, a, key, (min, max, unit));
                    }
                } else {
                    self.stat(m, 355., "Dash speed", a, "speed", (1., 120., 1.));
                    self.stat(m, 398., "Duration", a, "ticks", (1., 300., 1.));
                    self.stat(m, 441., "Lift", a, "lift", (0., 90., 1.));
                    toggle(m, 484., "Aimed", a, "aimed");
                    toggle(m, 527., "Break timber", a, "smash");
                    toggle(m, 570., "Die on hit", a, "die");
                }
                fit_hint("Timing uses 60 ticks per second. Speed is in cells per second. Volley spread is in radians.",Rect::new(RIGHT,662.,WIDTH,62.));
            }
            _ => {
                text("Natural spawns", RIGHT, 157., 22, LIGHT);
                fit_hint(
                    "Give this creature slots in each region's pool. A full pool holds ten slots.",
                    Rect::new(RIGHT, 195., WIDTH, 65.),
                );
                for (j, key) in ["Pines", "Sump", "Rime", "Bloom", "Caldera"]
                    .iter()
                    .enumerate()
                {
                    let pool = doc["regions"][key].as_array_mut().unwrap();
                    let y = 280. + j as f32 * 65.;
                    text(key, RIGHT, y + 7., 18, LIGHT);
                    let n = pool.iter().filter(|x| **x == def.id).count();
                    let d = cycle(
                        m,
                        Rect::new(RIGHT + 115., y, WIDTH - 115., 36.),
                        &format!("{n}     /     {} free", 10 - pool.len()),
                    );
                    if d > 0 && pool.len() < 10 {
                        pool.push(json!(def.id));
                    }
                    if d < 0 {
                        if let Some(j) = pool.iter().rposition(|x| *x == def.id) {
                            pool.remove(j);
                        }
                    }
                }
                fit_hint("World layers with custom population tables use their own lists. Edit those in the world editor.",Rect::new(RIGHT,631.,WIDTH,75.));
            }
        }
    }
}
