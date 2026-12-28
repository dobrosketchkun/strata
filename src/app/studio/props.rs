use super::*;

#[derive(Default)]
pub(super) struct Tools {
    mode: usize,
    mat: usize,
    stamp: usize,
    selected: usize,
    page: usize,
    drag: Option<Cell>,
    testing: bool,
    shape: bool,
    tex: Option<Texture2D>,
}
pub(super) fn add_plan(doc: &mut Value, source: Option<usize>) -> usize {
    let list = doc["prefabs"].as_array_mut().unwrap();
    let mut plan = source.map(|i| list[i].clone()).unwrap_or_else(|| {
        json!({
            "size":[88,72],"blocks":[{"material":"stone","at":[0,67],"size":[88,5]}],"parts":[]
        })
    });
    let mut n = list.len() + 1;
    while list.iter().any(|p| p["name"] == format!("Design {n}")) {
        n += 1
    }
    plan["name"] = json!(format!("Design {n}"));
    list.push(plan);
    list.len() - 1
}
fn push(v: &mut Value, item: Value) -> usize {
    if v.is_null() {
        *v = json!([])
    }
    let a = v.as_array_mut().unwrap();
    a.push(item);
    a.len() - 1
}
fn dims(part: &Value) -> Cell {
    match name(&part["type"]) {
        "crate" => (10, 10),
        "keg" => (8, 8),
        "body" => (
            name(&part["shape"][0]).len() as i32,
            part["shape"].as_array().unwrap().len() as i32,
        ),
        _ => (9, 9),
    }
}
fn unique(parts: &mut Value, part: Value) -> String {
    let mut i = 1;
    while !parts[format!("part{i}")].is_null() {
        i += 1;
    }
    let id = format!("part{i}");
    parts[&id] = part;
    id
}
fn place(plan: &mut Value, part: &str, at: Cell) -> usize {
    let mut n = 1;
    if let Some(list) = plan["parts"].as_array() {
        while list.iter().any(|s| s["id"] == format!("item{n}")) {
            n += 1;
        }
    }
    push(
        &mut plan["parts"],
        json!({"id":format!("item{n}"),"part":part,"at":at}),
    )
}
fn erase(plan: &mut Value, index: usize) {
    let removed = plan["parts"].as_array_mut().unwrap().remove(index);
    for item in plan["parts"].as_array_mut().unwrap() {
        if item["release"] == removed["id"] {
            item.as_object_mut().unwrap().remove("release");
        }
    }
}
impl Tools {
    fn canvas(&mut self, m: V, p: &Pack, i: usize, plan: &mut Value, parts: &Value) {
        tabs(
            m,
            Rect::new(296., 144., 514., 35.),
            &["Move", "Block", "Add part", "Remove"],
            &mut self.mode,
        );
        let mut mats = vec![
            "stone".into(),
            "timber".into(),
            "lamp".into(),
            "wall".into(),
        ];
        mats.extend(materials());
        let keys: Vec<_> = parts.as_object().unwrap().keys().cloned().collect();
        self.stamp = self.stamp.min(keys.len().saturating_sub(1));
        let hint = match self.mode {
            1 => {
                let d = cycle(m, Rect::new(296., 191., 514., 34.), &mats[self.mat]);
                self.mat = step(self.mat, d, mats.len());
                "Drag a rectangle in empty space."
            }
            2 if !keys.is_empty() => {
                let d = cycle(m, Rect::new(296., 191., 514., 34.), &keys[self.stamp]);
                self.stamp = step(self.stamp, d, keys.len());
                "Click to place the top left corner."
            }
            _ => {
                fit(
                    match self.mode {
                        0 => "Click a part to inspect it. Drag to move.",
                        2 => "Create a part in the inspector first.",
                        _ => "Click to remove a part or block.",
                    },
                    Rect::new(296., 191., 514., 34.),
                    17,
                    DIM,
                );
                "Gold outlines mark parts. Teal marks the selection."
            }
        };
        let bp = &p.catalog.prefabs[i].blueprint;
        let area = Rect::new(296., 238., 514., 437.);
        let (r, s) = board(area, bp.size(), 22.);
        let pos = v(r.x, r.y);
        let tex = self.tex.get_or_insert_with(|| {
            let w = bp.instantiate();
            let mut canvas = Canvas::new(bp.size());
            canvas.render(&w, (0, 0), (0, 0), None);
            canvas.texture()
        });
        panel(area, 0x0c1621);
        draw_texture_ex(
            tex,
            r.x,
            r.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(v(r.w, r.h)),
                ..Default::default()
            },
        );
        paint_grid(r, s);
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 2., color(LINE));
        let at = cell((m - pos) / s);
        let inside = point_in(m - pos, v(r.w, r.h));
        let pressed = inside && is_mouse_button_pressed(MouseButton::Left);
        let outline = |p: Cell, size: Cell, ink| {
            let a = (pos + xy(p) * s).max(pos);
            let b = (pos + (xy(p) + xy(size)) * s).min(pos + v(r.w, r.h));
            if a.x < b.x && a.y < b.y {
                draw_rectangle_lines(a.x, a.y, b.x - a.x, b.y - a.y, 2., color(ink));
            }
        };
        let mut hit = None;
        for (j, item) in plan["parts"].as_array().into_iter().flatten().enumerate() {
            let a = pair(&item["at"]);
            let size = dims(&parts[name(&item["part"])]);
            let local = xy(at) - xy(a);
            if inside && point_in(local, xy(size)) {
                hit = Some(j)
            }
            outline(a, size, if j == self.selected { TEAL } else { AMBER });
        }
        match self.mode {
            0 => {
                if let Some(j) = hit.filter(|_| pressed) {
                    self.selected = j;
                    self.drag = Some(at)
                }
                if let Some(start) = self.drag {
                    let item = &mut plan["parts"][self.selected];
                    let a = cell(xy(pair(&item["at"])) + xy(at) - xy(start));
                    outline(a, dims(&parts[name(&item["part"])]), LIGHT);
                    if !is_mouse_button_down(MouseButton::Left) {
                        if inside {
                            item["at"] = json!(a);
                        }
                        self.drag = None;
                    }
                }
            }
            1 => {
                if pressed {
                    self.drag = Some(at)
                }
                if let Some(start) = self.drag {
                    let area = engine::blueprint::Area::between(start, at);
                    outline(area.origin, area.size, TEAL);
                    if !is_mouse_button_down(MouseButton::Left) {
                        if inside {
                            push(
                                &mut plan["blocks"],
                                json!({"at":area.origin,"size":area.size,"material":mats[self.mat]}),
                            );
                        }
                        self.drag = None;
                    }
                }
            }
            2 if inside && !keys.is_empty() => {
                let id = &keys[self.stamp];
                outline(at, dims(&parts[id]), TEAL);
                if pressed {
                    self.selected = place(plan, id, at);
                }
            }
            3 if inside => {
                if let Some(j) = hit {
                    let item = &plan["parts"][j];
                    outline(
                        pair(&item["at"]),
                        dims(&parts[name(&item["part"])]),
                        0xff7676,
                    );
                    if pressed {
                        erase(plan, j)
                    }
                } else if let Some(blocks) = plan.get_mut("blocks").and_then(Value::as_array_mut) {
                    if let Some(j) = blocks
                        .iter()
                        .position(|b| point_in(xy(at) - xy(pair(&b["at"])), xy(pair(&b["size"]))))
                    {
                        outline(pair(&blocks[j]["at"]), pair(&blocks[j]["size"]), 0xff7676);
                        if pressed {
                            blocks.remove(j);
                        }
                    }
                }
            }
            _ => {}
        }
        fit(hint, Rect::new(296., 686., 514., 41.), 16, DIM);
    }
}
impl State {
    pub(super) fn props(&mut self, m: V, p: &Pack, doc: &mut Value) -> Result<(), String> {
        let i = self.plan;
        let mut plan = doc["prefabs"][i].clone();
        let parts = &mut doc["parts"];
        let n = plan["parts"].as_array().map_or(0, Vec::len);
        self.prop.selected = self.prop.selected.min(n.saturating_sub(1));
        fit(
            name(&plan["name"]),
            Rect::new(296., 89., 362., 39.),
            23,
            LIGHT,
        );
        if button(
            Rect::new(669., 90., 141., 37.),
            if self.prop.testing {
                "Edit design"
            } else {
                "Test"
            },
            true,
            m,
        ) {
            self.prop.testing = !self.prop.testing;
            self.prop.shape = false;
            self.trial = None;
        }
        if self.prop.testing {
            if self.trial.is_none() {
                self.trial = Some(Trial::new(p, i, false)?);
            }
            if self.trial.as_mut().unwrap().show(m, p, None) {
                self.trial = None
            }
        } else if self.prop.shape && n > 0 {
            let id = name(&plan["parts"][self.prop.selected]["part"]);
            if button(Rect::new(296., 146., 514., 37.), "Back to design", true, m) {
                self.prop.shape = false;
            }
            if let Some(shape) = self.pixels(
                m,
                Rect::new(296., 200., 514., 439.),
                &parts[id]["shape"],
                [0; 4],
                b'#',
            ) {
                parts[id]["shape"] = shape;
            }
            fit(
                "Left paints. Right erases. Keep the shape connected.",
                Rect::new(296., 646., 514., 33.),
                16,
                DIM,
            );
            fit("Body grid", Rect::new(296., 689., 242., 35.), 17, TEAL);
        } else {
            self.prop.canvas(m, p, i, &mut plan, parts);
        }
        if button(Rect::new(RIGHT, 92., WIDTH, 34.), "Rename design", false, m) {
            self.ask(
                "Design name",
                format!("/prefabs/{i}/name"),
                name(&plan["name"]),
            );
        }
        for (j, key) in ["Width", "Height"].into_iter().enumerate() {
            if let Some(val) = self.number(
                m,
                139. + j as f32 * 40.,
                key,
                int(&plan["size"][j]) as f64,
                (3., [320., 180.][j], 1.),
            ) {
                plan["size"][j] = val;
            }
        }
        panel(Rect::new(RIGHT, 225., WIDTH, 1.), LINE);
        let n = plan["parts"].as_array().map_or(0, Vec::len);
        self.prop.selected = self.prop.selected.min(n.saturating_sub(1));
        if n > 0 {
            let item = &plan["parts"][self.prop.selected];
            let d = cycle(
                m,
                Rect::new(RIGHT, 240., WIDTH, 34.),
                &format!("{}    /    {}", name(&item["id"]), name(&item["part"])),
            );
            if d != 0 {
                self.prop.selected = step(self.prop.selected, d, n);
                self.prop.shape = false
            }
            tabs(
                m,
                Rect::new(RIGHT, 287., WIDTH, 34.),
                &["Placement", "Part settings"],
                &mut self.prop.page,
            );
            let j = self.prop.selected;
            let key = name(&plan["parts"][j]["part"]).to_string();
            if self.prop.page == 0 {
                let mut targets = vec![String::new()];
                targets.extend(
                    plan["parts"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .enumerate()
                        .filter(|(k, b)| *k != j && !parts[name(&b["part"])]["axle"].is_null())
                        .map(|(_, b)| name(&b["id"]).to_string()),
                );
                let item = &mut plan["parts"][j];
                for (axis, label) in ["Left", "Top"].iter().enumerate() {
                    if let Some(v) = self.number(
                        m,
                        341. + axis as f32 * 44.,
                        label,
                        int(&item["at"][axis]) as f64,
                        (0., [319., 179.][axis], 1.),
                    ) {
                        item["at"][axis] = v;
                    }
                }
                if parts[&key]["type"] == "body" {
                    self.stat(m, 429., "Spin", item, "spin", (-30., 30., 0.5));
                }
                let mut scripts = vec![String::new()];
                scripts.extend_from_slice(p.catalog.scripts().names());
                if let Some(s) = option(m, 473., "Behavior", name(&item["script"]), &scripts) {
                    actors::optional(item, "script", s)
                }
                if let Some(t) = option(m, 517., "Release", name(&item["release"]), &targets) {
                    actors::optional(item, "release", t)
                }
                fit_hint("Release links this part to a pinned body. A script can control when the link fires.",Rect::new(RIGHT,562.,WIDTH,64.));
            } else {
                let item = &mut plan["parts"][j];
                let part = &mut parts[&key];
                match name(&part["type"]) {
                    "capsule" => {
                        if let Some(s) =
                            option(m, 336., "Payload", name(&part["material"]), &materials())
                        {
                            part["material"] = json!(s)
                        }
                        for (j, (label, k, lo, hi)) in [
                            ("Count", "count", 1., 256.),
                            ("Kick speed", "kick", 1., 125.),
                            ("Impact", "impact", 1., 120.),
                            ("Blast", "blast", 0., 32.),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            self.stat(m, 375. + j as f32 * 39., label, part, k, (lo, hi, 1.));
                        }
                        toggle(m, 531., "Armed", part, "armed");
                    }
                    "weight" => {
                        self.stat(m, 339., "Length", part, "length", (1., 200., 1.));
                        self.stat(m, 381., "Kicks", part, "links", (1., 3., 1.));
                    }
                    "keg" => toggle(m, 339., "Armed", part, "armed"),
                    "body" => {
                        toggle(m, 339., "Stone", part, "stone");
                        if button(
                            Rect::new(RIGHT, 381., WIDTH, 34.),
                            "Paint shape",
                            self.prop.shape,
                            m,
                        ) {
                            self.prop.shape = !self.prop.shape;
                            self.prop.testing = false;
                            self.trial = None;
                        }
                        let (w, h) = dims(part);
                        let pin = !part["axle"].is_null();
                        if button(
                            Rect::new(RIGHT, 423., WIDTH, 34.),
                            if pin { "Remove axle" } else { "Pin center" },
                            pin,
                            m,
                        ) {
                            if pin {
                                part.as_object_mut().unwrap().remove("axle");
                            } else {
                                part["axle"] = json!([w / 2, h / 2]);
                            }
                        } else if pin {
                            for (j, s) in ["Axle X", "Axle Y"].iter().enumerate() {
                                let limit = [w, h][j] - 1;
                                if limit > 0 {
                                    if let Some(n) = self.number(
                                        m,
                                        465. + j as f32 * 42.,
                                        s,
                                        int(&part["axle"][j]) as f64,
                                        (0., limit as f64, 1.),
                                    ) {
                                        part["axle"][j] = n;
                                    }
                                }
                            }
                        }
                    }
                    _ => fit(
                        "Crates use fixed physics.",
                        Rect::new(RIGHT, 340., WIDTH, 40.),
                        17,
                        DIM,
                    ),
                }
                fit(
                    "Part settings apply to every copy.",
                    Rect::new(RIGHT, 564., WIDTH, 30.),
                    16,
                    AMBER,
                );
                if button(
                    Rect::new(RIGHT, 598., WIDTH, 33.),
                    "Make this copy independent",
                    false,
                    m,
                ) {
                    let copy = parts[&key].clone();
                    item["part"] = json!(unique(parts, copy));
                }
            }
        } else {
            fit_hint("Use Add part or create a new part below. Draw a support first for hanging weights.",Rect::new(RIGHT,290.,WIDTH,110.));
        }
        text("Create part", RIGHT, 650., 17, DIM);
        for (j, label) in ["Body", "Capsule", "Crate", "Keg", "Weight"]
            .iter()
            .enumerate()
        {
            if button(
                Rect::new(RIGHT + 79. * j as f32, 684., 72., 37.),
                label,
                false,
                m,
            ) {
                let part = match j {
                    0 => json!({"type":"body","shape":vec!["############";8]}),
                    1 => {
                        json!({"type":"capsule","material":"Water","count":90,"kick":70,"impact":6,"blast":0})
                    }
                    2 => json!({"type":"crate"}),
                    3 => json!({"type":"keg"}),
                    _ => json!({"type":"weight","length":30,"links":2}),
                };
                let id = unique(parts, part);
                self.prop.stamp = parts
                    .as_object()
                    .unwrap()
                    .keys()
                    .position(|k| *k == id)
                    .unwrap();
                self.prop.shape = false;
                self.prop.testing = false;
                self.prop.mode = 2;
            }
        }
        doc["prefabs"][i] = plan;
        if doc != &p.docs[2] {
            self.prop.tex = None;
        }
        Ok(())
    }
}
