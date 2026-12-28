use super::*;
const GROUPS: [(&str, &str, usize); 5] = [
    ("deposits", "Deposits", 7),
    ("pockets", "Natural pockets", 24),
    ("structures", "Structures", 24),
    ("creatures", "Creatures", 10),
    ("props", "Props", 5),
];

impl Atlas {
    pub(super) fn inspector(&mut self, m: V) -> Result<(), String> {
        frame(Rect::new(924., 76., 336., 282.));
        text("World layers", 939., 89., 21, LIGHT);
        let total = self.d.map.biomes.len().div_ceil(5);
        self.page = self.page.min(total - 1);
        if total > 1 {
            let delta = cycle(
                m,
                Rect::new(1116., 84., 130., 30.),
                &format!("{} / {}", self.page + 1, total),
            );
            self.page = step(self.page, delta, total);
        }
        for slot in 0..5 {
            let i = self.page * 5 + slot;
            let Some(b) = self.d.map.biomes.get(i) else {
                break;
            };
            let r = Rect::new(937., 122. + slot as f32 * 37., 310., 33.);
            let ink = b
                .rim
                .unwrap_or([0xaed681, AMBER, 0x8adbff, 0xe89ef6, 0xff8357][b.style as usize]);
            let clicked = face(r, b.id == self.d.sel().biome, m);
            panel(Rect::new(951., r.y + 11., 11., 11.), ink);
            fit(&b.name, Rect::new(966., r.y, 200., 33.), 16, LIGHT);
            fit(
                &format!("Y {}", b.site.y),
                Rect::new(1167., r.y, 76., 33.),
                15,
                DIM,
            );
            if clicked {
                self.d.select_biome(i);
                self.table = 0;
                self.choice = 0;
                self.notice.clear();
            }
        }
        let layer = self.d.selected().index as usize;
        if glyph(m, Rect::new(937., 312., 114., 34.), "New layer", false) {
            self.dialog = Some(Dialog::Layer(0));
            self.notice.clear();
        }
        for (i, label) in ["Up", "Down", "Remove"].into_iter().enumerate() {
            let r = Rect::new(
                1057. + i as f32 * 57.,
                312.,
                if i == 2 { 76. } else { 52. },
                34.,
            );
            let len = self.d.map.biomes.len();
            let enabled = layer >= 2
                && match i {
                    0 => layer > 2,
                    1 => layer + 1 < len,
                    _ => len > 3,
                };
            if face(r, false, m) && enabled {
                self.d.change(|doc, s| {
                    let layers = doc["layouts"][&s.layout].as_array_mut().unwrap();
                    let index = layer - 2;
                    match i {
                        0 => layers.swap(index, index - 1),
                        1 => layers.swap(index, index + 1),
                        _ => {
                            layers.remove(index);
                            s.biome = layers[index.min(layers.len() - 1)]
                                .as_str()
                                .unwrap()
                                .to_string();
                        }
                    }
                })?;
                self.page = self.d.selected().index as usize / 5;
            }
            fit(label, r, 15, if enabled { LIGHT } else { DIM });
        }
        frame(Rect::new(924., 370., 336., 382.));
        if glyph(m, Rect::new(937., 382., 150., 34.), "Terrain", !self.tables) {
            self.tables = false
        }
        if glyph(
            m,
            Rect::new(1093., 382., 154., 34.),
            "Population",
            self.tables,
        ) {
            self.tables = true
        }
        if self.tables {
            self.population(m)
        } else {
            self.terrain(m)
        }
    }
    fn terrain(&mut self, m: V) -> Result<(), String> {
        let style = self.d.selected().style;
        let delta = cycle(m, Rect::new(937., 427., 146., 30.), &format!("{style:?}"));
        let index = self.d.selected().index;
        if delta != 0 {
            if index < 2 {
                return Err("The surface and landing styles are fixed".into());
            }
            let i = step(style as usize - 1, delta, 4) + 1;
            self.d.change(|doc, s| {
                doc["biomes"][&s.biome]["style"] = json!(format!("{:?}", regions::REGIONS[i]))
            })?;
        }
        if glyph(m, Rect::new(1090., 427., 76., 30.), "Name", false) {
            self.ask("name", self.d.selected().name.clone())
        }
        if glyph(m, Rect::new(1172., 427., 75., 30.), "Guide", false) {
            self.ask("guide", self.d.selected().guide.clone())
        }
        let height = match index {
            0 => ("Surface Y", "ground", -3000., -300., 1.),
            1 => ("Deep start", "deep_start", 245., 2000., 1.),
            _ => ("Height", "height", 260., 3000., 1.),
        };
        let params = [
            height,
            ("Cave width", "scale", 10., 400., 1.),
            ("Cave height", "scale", 10., 400., 1.),
            ("Opening", "opening", 0., 0.5, 1000.),
            ("Pockets", "pocket_threshold", 0.5, 1.2, 100.),
            ("Ore width", "ore_width", 0., 1., 100.),
        ];
        for (i, (label, key, lo, hi, factor)) in params.into_iter().enumerate() {
            let y = 480. + i as f32 * 37.;
            let row = if i == 0 && index < 2 {
                self.d.doc()
            } else {
                self.d.definition()
            };
            let value = if key == "scale" {
                &row[key][i - 1]
            } else {
                &row[key]
            };
            let mut value = value.as_f64().unwrap() as f32;
            let hit = Rect::new(1036., y - 14., 149., 28.);
            if hit.contains(m) && is_mouse_button_pressed(MouseButton::Left) {
                self.slider = Some(i)
            }
            let active = self.slider == Some(i);
            if active {
                let t = ((m.x - 1041.) / 139.).clamp(0., 1.);
                value = ((lo + t * (hi - lo)) * factor).round() / factor;
                if !is_mouse_button_down(MouseButton::Left) {
                    self.slider = None;
                    let number = if factor == 1. {
                        json!(value as i32)
                    } else {
                        json!((value * factor).round() as f64 / factor as f64)
                    };
                    self.d.change(|doc, s| {
                        if i == 0 && index < 2 {
                            doc[key] = number
                        } else if key == "scale" {
                            doc["biomes"][&s.biome][key][i - 1] = number
                        } else {
                            doc["biomes"][&s.biome][key] = number
                        }
                    })?;
                }
            }
            text(label, 939., y - 9., 16, DIM);
            let x = 1041. + 139. * (value - lo) / (hi - lo);
            let ink = if active || hit.contains(m) {
                AMBER
            } else {
                TEAL
            };
            panel(Rect::new(1041., y - 2., 139., 4.), LINE);
            panel(Rect::new(1041., y - 2., x - 1041., 4.), ink);
            panel(Rect::new(x - 3., y - 7., 6., 14.), ink);
            fit(
                &value.to_string(),
                Rect::new(1187., y - 15., 61., 30.),
                16,
                LIGHT,
            );
        }
        for (i, (key, label, rgb)) in [
            ("rock", "Rock", self.d.selected().rock),
            ("rim", "Rim", self.d.selected().rim),
        ]
        .into_iter()
        .enumerate()
        {
            let r = Rect::new(937. + i as f32 * 156., 695., 151., 40.);
            if face(r, false, m) {
                self.ask(key, rgb.map_or_else(|| "".into(), |c| format!("{c:06x}")))
            }
            if let Some(c) = rgb {
                panel(Rect::new(r.x + 10., r.y + 13., 14., 14.), c);
            }
            fit(
                &format!(
                    "{label}  {}",
                    rgb.map_or_else(|| "Auto".into(), |c| format!("{c:06X}"))
                ),
                Rect::new(r.x + 24., r.y, 124., r.h),
                15,
                LIGHT,
            );
        }
        Ok(())
    }
    fn population(&mut self, m: V) -> Result<(), String> {
        let delta = cycle(m, Rect::new(937., 427., 310., 32.), GROUPS[self.table].1);
        if delta != 0 {
            self.table = step(self.table, delta, GROUPS.len());
            self.choice = 0;
        }
        let (field, _, limit) = GROUPS[self.table];
        let mut options = match field {
            "structures" => [
                "pool", "terraces", "bridge", "hoist", "dam", "tower", "grotto",
            ]
            .into_iter()
            .map(String::from)
            .chain(keys(&self.d.doc()["structures"]))
            .collect(),
            "creatures" => entities::catalog()
                .creatures
                .iter()
                .map(|c| c.id.clone())
                .collect(),
            "props" => vec!["crate".to_string(), "keg".into(), "weight".into()],
            _ => names()
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<String>>(),
        };
        let inherited = self.d.definition()[field].is_null();
        let mut entries = if inherited && field == "creatures" {
            let c = entities::catalog();
            (0..10)
                .filter_map(|i| c.pick(self.d.selected().style, i).map(|p| json!(p.id)))
                .collect::<Vec<_>>()
        } else if inherited && field == "pockets" {
            self.d.definition()["deposits"].as_array().unwrap().clone()
        } else {
            self.d.definition()[field].as_array().unwrap().clone()
        };
        let mut changed = false;
        let count = entries.len();
        fit(
            &format!("{count} / {limit}    ·    Click an entry to remove"),
            Rect::new(937., 466., 310., 23.),
            15,
            DIM,
        );
        let columns = if limit <= 10 { 2 } else { 3 };
        let w = 312. / columns as f32;
        for (i, s) in entries.iter().enumerate() {
            let r = Rect::new(
                937. + (i % columns) as f32 * w,
                493. + (i / columns) as f32 * 23.,
                w - 4.,
                21.,
            );
            if face(r, false, m) {
                entries.remove(i);
                changed = true;
                break;
            }
            fit(s.as_str().unwrap(), r, 14, LIGHT);
        }
        self.choice = self.choice.min(options.len() - 1);
        let delta = cycle(m, Rect::new(937., 686., 223., 30.), &options[self.choice]);
        self.choice = step(self.choice, delta, options.len());
        if glyph(m, Rect::new(1167., 686., 80., 30.), "Add", true) {
            if count >= limit {
                return Err(format!("Remove an entry first. Limit is {limit}"));
            }
            entries.push(json!(options.remove(self.choice)));
            changed = true;
        }
        if changed {
            self.d
                .change(|doc, s| doc["biomes"][&s.biome][field] = Value::Array(entries))?;
        }
        if matches!(field, "pockets" | "creatures") {
            if glyph(
                m,
                Rect::new(937., 721., 310., 25.),
                if inherited {
                    "Using inherited choices"
                } else {
                    "Restore inherited choices"
                },
                inherited,
            ) {
                self.d.change(|doc, s| {
                    doc["biomes"][&s.biome]
                        .as_object_mut()
                        .unwrap()
                        .remove(field);
                })?;
            }
        } else {
            fit(
                "Repeat entries to increase their share.",
                Rect::new(937., 721., 310., 25.),
                14,
                DIM,
            );
        }
        Ok(())
    }
}
