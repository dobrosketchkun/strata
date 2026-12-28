use super::*;

pub(super) struct Trial {
    world: World,
    wildlife: Wildlife,
    target: V,
    damage: i32,
    clock: Clock,
    paused: bool,
    canvas: Canvas,
    texture: Texture2D,
}
fn test_room(def: &entities::Creature) -> (World, Wildlife) {
    let mut w = World::with_options(
        (170, 72),
        37,
        world::WorldOptions {
            player_half: mine::TERRAIN_OPTIONS.player_half,
            incendiary_blasts: true,
            ..Default::default()
        },
    );
    w.rect(0, 64, 170, 8, ROCK);
    w.rect(0, 0, 3, 64, WALL);
    w.rect(167, 0, 3, 64, WALL);
    w.rect(7, 62, 3, 2, LAMP);
    w.rect(160, 62, 3, 2, LAMP);
    w.rebuild();
    let mut mobs = Wildlife::default();
    let y = if def.flies {
        34.
    } else {
        64. - def.skin.half().y
    };
    mobs.mobs.push(Monster::spawn(def, v(54., y)));
    (w, mobs)
}
fn machine(bp: &engine::blueprint::Blueprint) -> Result<World, String> {
    let (w, h) = bp.size();
    let size = ((w + 32).max(88), (h + 28).max(72));
    let mut world = World::with_options(
        size,
        37,
        world::WorldOptions {
            incendiary_blasts: true,
            ..Default::default()
        },
    );
    world.rect(0, size.1 - 5, size.0, 5, ROCK);
    world.rebuild();
    bp.place(&mut world, ((size.0 - w) / 2, size.1 - 5 - h), None)?;
    Ok(world)
}
fn tick(
    world: &mut World,
    mobs: &mut Wildlife,
    defs: &entities::Catalog,
    target: V,
    actor: bool,
) -> i32 {
    mobs.colliders(world);
    gameplay::advance_with(world, actor.then_some((target, V::ZERO)), defs);
    if actor {
        mobs.tick_with(world, target, defs).map_or(0, |h| h.0)
    } else {
        0
    }
}
impl Trial {
    pub fn new(p: &Pack, i: usize, actor: bool) -> Result<Self, String> {
        let (world, wildlife) = if actor {
            test_room(&p.catalog.creatures[i])
        } else {
            (
                machine(&p.catalog.prefabs[i].blueprint)?,
                Wildlife::default(),
            )
        };
        let canvas = Canvas::new(world.size);
        let texture = canvas.texture();
        Ok(Self {
            world,
            wildlife,
            target: v(111., 59.),
            damage: 0,
            clock: Clock::default(),
            paused: false,
            canvas,
            texture,
        })
    }
    pub fn show(&mut self, m: V, p: &Pack, actor: Option<usize>) -> bool {
        let y = if actor.is_some() { 413. } else { 143. };
        let area = Rect::new(
            296.,
            y + 52.,
            514.,
            if actor.is_some() { 216. } else { 476. },
        );
        let (r, s) = board(area, self.world.size, 8.);
        let label = if actor.is_some() {
            "Attack test"
        } else {
            "Physics test"
        };
        text(label, 298., y + 6., 21, LIGHT);
        if button(
            Rect::new(528., y, 92., 34.),
            if self.paused { "Play" } else { "Pause" },
            self.paused,
            m,
        ) {
            self.paused = !self.paused;
        }
        let step = button(Rect::new(627., y, 87., 34.), "Step", false, m);
        if step {
            self.paused = true
        }
        let reset = button(Rect::new(721., y, 89., 34.), "Reset", false, m);
        if r.contains(m) {
            let at = (m - v(r.x, r.y)) / s;
            if is_mouse_button_pressed(MouseButton::Right) {
                self.world.cut(at, 9., Tool::Blast);
            } else if actor.is_some() && is_mouse_button_down(MouseButton::Left) {
                self.target = at;
            } else if actor.is_none() && is_mouse_button_pressed(MouseButton::Left) {
                let rigid = &mut self.world.rigid;
                if let Some(h) = rigid
                    .parts
                    .iter()
                    .find(|(h, b)| rigid.contains(**h, b, at))
                    .map(|(h, _)| *h)
                {
                    let dir = if at.x < self.world.size.0 as f32 * 0.5 {
                        1.
                    } else {
                        -1.
                    };
                    rigid.kick(h, v(dir, -0.56).normalize(), at);
                }
            }
        }
        for _ in 0..self.clock.due(get_frame_time() as f64, self.paused, step) {
            self.damage += tick(
                &mut self.world,
                &mut self.wildlife,
                &p.catalog,
                self.target,
                actor.is_some(),
            );
        }
        self.canvas.render(&self.world, (0, 0), (0, 0), None);
        if let Some(i) = actor {
            for a in &self.wildlife.mobs {
                self.canvas.draw_actor(
                    a,
                    cell(a.pos),
                    &p.catalog.creatures[i],
                    &p.art.creatures[&a.kind],
                );
            }
            self.canvas.shots(&self.wildlife.shots, V::ZERO);
        }
        self.canvas.draw(&self.texture, v(r.x, r.y), v(r.w, r.h));
        if actor.is_some() {
            let q = v(r.x, r.y) + self.target * s;
            draw_circle_lines(q.x, q.y, 11., 2., color(TEAL));
            draw_circle(q.x, q.y, 3., color(TEAL));
        }
        let info = if actor.is_some() {
            format!(
                "Tick {}     /     HP {}     /     Damage dealt {}",
                self.world.tick,
                self.wildlife.mobs.first().map_or(0, |a| a.hp),
                self.damage
            )
        } else {
            format!(
                "Tick {}     /     Bodies {}     /     Particles {}",
                self.world.tick,
                self.world.rigid.parts.len(),
                self.world.p.len()
            )
        };
        let fault = gameplay::fault(&self.world)
            .or_else(|| self.wildlife.mobs.first()?.brain.as_ref()?.fault.clone());
        fit(
            fault.as_deref().unwrap_or(&info),
            Rect::new(296., 690., 514., 38.),
            17,
            if fault.is_some() { AMBER } else { TEAL },
        );
        if actor.is_none() {
            fit(
                "Click a body to kick it. Right-click to blast.",
                Rect::new(296., 651., 514., 32.),
                16,
                DIM,
            )
        }
        reset
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn live_trial_fires_the_unsaved_variant() {
        let root = tempfile::tempdir().unwrap();
        let mut p = Pack::open(root.path().into()).unwrap();
        let mut doc = p.docs[0].clone();
        let i = actors::variant(&mut doc, 3);
        let a = &mut doc["creatures"][i];
        a["range"] = json!(150);
        a["sight"] = json!(155);
        a["windup"] = json!(2);
        a["attack"] =
            json!({"type":"volley","material":"Water","speed":45,"lifetime":200,"count":7});
        p.edit(0, doc).unwrap();
        let (mut w, mut mobs) = test_room(&p.catalog.creatures[i]);
        for _ in 0..30 {
            tick(&mut w, &mut mobs, &p.catalog, v(112., 49.), true);
        }
        assert_eq!(mobs.shots.len(), 7);
        assert!(mobs.shots.iter().all(|s| s.material == fluid::Kind::Water));
        assert!(!root.path().join("creatures.json").exists());
    }
    #[test]
    fn every_prefab_fits_the_trial() {
        for prefab in &entities::catalog().prefabs {
            let mut w = machine(&prefab.blueprint).unwrap();
            gameplay::advance(&mut w, None);
            assert!(gameplay::fault(&w).is_none());
        }
    }
}
