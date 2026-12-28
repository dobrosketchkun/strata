use super::*;
use crate::{
    monsters::{Monster, Shot, Species},
    world::World,
};
use fluid::Kind;

const AREA: Rect = Rect::new(245., 137., 576., 324.);
fn arena(b: &Book, role: usize, index: usize, pool: Kind, biome: usize) -> Result<Mine, String> {
    let mut w = World::with_options(
        Zoom::Close.size(),
        37,
        world::WorldOptions {
            tile_size: None,
            ..mine::TERRAIN_OPTIONS
        },
    );
    w.rect(0, 99, 192, 9, WALL);
    w.rect(0, 77, 47, 22, ROCK);
    w.rect(0, 71, 39, 6, ROCK);
    w.rect(139, 74, 53, 25, ROCK);
    w.rect(154, 66, 38, 8, ROCK);
    w.rect(127, 47, 5, 52, WOOD);
    w.rect(109, 43, 40, 5, WOOD);
    w.rect(148, 43, 4, 31, WOOD);
    w.rect(18, 67, 3, 4, LAMP);
    w.rect(174, 62, 3, 4, LAMP);
    w.fill(52, 81, 70, 17, pool);
    w.rebuild();
    let map = worldgen::shared().clone();
    let site = map.biomes[biome].site.round();
    let mut g = Mine::from_world(37, map, w).map_err(|e| e.to_string())?;
    g.zoom = Zoom::Close;
    g.origin = site - v(28., 54.);
    g.pos = site;
    g.camera = g.origin + xy(g.world.size) * 0.5;
    g.hover = true;
    g.health = 70;
    if let Some(name) = b.doc[LISTS[role]][index]["script"].as_str() {
        if role == 0 {
            g.powers.equip_with(name, &b.rules)?
        } else {
            g.powers.toggle_with(name, &b.rules)?
        }
    }
    Ok(g)
}

pub(super) struct Range {
    g: Mine,
    canvas: Canvas,
    tex: Texture2D,
    bg: Canvas,
    clock: Clock,
    paused: bool,
    repeat: bool,
    aim: V,
    queued: bool,
    held: bool,
    pub pool: Kind,
    biome: usize,
    revision: (usize, usize, u64, Kind, usize),
}
impl Range {
    pub fn new(b: &Book, s: &State) -> Result<Self, String> {
        let canvas = Canvas::new(Zoom::Close.size());
        let biome = worldgen::shared().at(mine::START.y as i32).index as usize;
        let pool = Kind::Water;
        let g = arena(b, s.role, s.index, pool, biome)?;
        Ok(Self {
            g,
            tex: canvas.texture(),
            canvas,
            bg: Canvas::background(37),
            clock: Clock::default(),
            paused: false,
            repeat: false,
            aim: v(109., 58.),
            queued: arg("--capture"),
            held: false,
            pool,
            biome,
            revision: (s.role, s.index, b.revision, pool, biome),
        })
    }
    pub fn draw(&mut self, m: V, s: &mut State, b: &Book) -> Result<(), String> {
        frame(Rect::new(233., 76., 600., 666.));
        text("Test range", 245., 93., 22, LIGHT);
        let reset = button(Rect::new(566., 87., 81., 35.), "Reset", false, m);
        if button(
            Rect::new(653., 87., 83., 35.),
            if self.paused { "Run" } else { "Pause" },
            false,
            m,
        ) {
            self.paused = !self.paused
        }
        let step_tick = button(Rect::new(742., 87., 79., 35.), "Step", false, m);
        if step_tick {
            self.paused = true
        }
        let mat = self.pool.material();
        if button(
            Rect::new(245., 575., 280., 40.),
            &format!("Pool    /    {}", mat.name),
            false,
            m,
        ) {
            s.dialog = Some(Dialog::Material(true))
        }
        panel(Rect::new(257., 587., 16., 16.), mat.color);
        let map = worldgen::shared();
        let delta = cycle(
            m,
            Rect::new(538., 575., 283., 40.),
            &map.biomes[self.biome].name,
        );
        self.biome = step(self.biome, delta, map.biomes.len());
        let revision = (s.role, s.index, b.revision, self.pool, self.biome);
        if reset || self.revision != revision {
            self.g = arena(b, s.role, s.index, self.pool, self.biome)?;
            self.revision = revision;
            self.queued = false;
            self.clock = Clock::default();
        }
        let g = &mut self.g;
        let hover = AREA.contains(m);
        if is_mouse_button_pressed(MouseButton::Left) {
            self.held = hover;
            self.queued |= hover;
        }
        self.held &= is_mouse_button_down(MouseButton::Left);
        if hover {
            self.aim = (m - v(AREA.x, AREA.y)) / 3.
        }
        if button(
            Rect::new(245., 521., 134., 40.),
            if s.role == 0 { "Cast" } else { "Blast" },
            true,
            m,
        ) {
            self.queued = true
        }
        if button(Rect::new(386., 521., 139., 40.), "Repeat", self.repeat, m) {
            self.repeat = !self.repeat
        }
        if button(Rect::new(532., 521., 142., 40.), "Add creature", false, m)
            && g.wildlife.mobs.len() < 12
        {
            g.wildlife
                .mobs
                .push(Monster::new(Species::Tick, v(119., 34.)))
        }
        if button(Rect::new(681., 521., 140., 40.), "Hit player", false, m) {
            g.wildlife.shots.push(Shot::incoming(
                g.pos - g.origin - v(0., 5.),
                v(-15., 0.),
                Kind::Fire,
                10,
            ))
        }
        let target = g.origin + self.aim;
        for _ in 0..self.clock.due(
            get_frame_time() as f64,
            self.paused || s.dialog.is_some(),
            step_tick,
        ) {
            let input = Input {
                fly: (hover && is_mouse_button_down(MouseButton::Right)).then_some(target),
                aim: (self.queued || self.held || self.repeat).then_some(target),
                ..Default::default()
            };
            self.queued = false;
            g.advance_local(input, &b.rules);
            g.camera = g.origin + xy(g.world.size) * 0.5;
        }
        mine_frame(g, &mut self.canvas, &self.bg, target);
        self.canvas
            .draw(&self.tex, v(AREA.x, AREA.y), v(AREA.w, AREA.h));
        let cursor = v(AREA.x, AREA.y) + self.aim * 3.;
        draw_circle_lines(cursor.x, cursor.y, 8., 1.5, color(TEAL));
        draw_circle(cursor.x, cursor.y, 1.6, color(LIGHT));
        let (name, _) = self.canvas.inspect(cell(self.aim));
        fit(name, Rect::new(245., 468., 159., 38.), 17, TEAL);
        let instance = if s.role == 0 {
            g.powers.equipped()
        } else {
            g.powers
                .event(b.doc["events"][s.index]["script"].as_str().unwrap_or(""))
        };
        let timer = instance.map_or(0, |i| i.timer);
        fit(
            &format!(
                "{} HP     Guard {}     Timer {}     Kills {}",
                g.health, g.grace, timer, g.wildlife.kills
            ),
            Rect::new(402., 468., 419., 38.),
            17,
            LIGHT,
        );
        let info = if g.health == 0 {
            "Player down. Click Reset.".into()
        } else if let Some(fault) = g.script_fault() {
            fault
        } else if self.paused {
            "Paused. Click to queue a shot, then Step or Run.".into()
        } else if s.role == 1 {
            "This event is active. Blast, add a creature or hit the player.".into()
        } else {
            "Hold left to cast. Right-click and drag to fly.".into()
        };
        fit(
            &info,
            Rect::new(245., 626., 576., 34.),
            17,
            if g.health == 0 || g.script_fault().is_some() {
                AMBER
            } else {
                DIM
            },
        );
        panel(Rect::new(245., 670., 576., 1.), LINE);
        fit_hint(
            b.doc[LISTS[s.role]][s.index]["hint"]
                .as_str()
                .unwrap_or("Create a new entry to start."),
            Rect::new(245., 678., 576., 52.),
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::script::{Director, Role};

    fn draft() -> Book {
        let dir = tempfile::tempdir().unwrap();
        Book::open(dir.path().to_owned()).unwrap()
    }
    #[test]
    fn unsaved_bolt_hits_thin_cover_and_cannot_damage_creature_behind_it() {
        let mut b = draft();
        let index = b.add("abilities", None).unwrap();
        let mut doc = b.doc.clone();
        let action = &mut doc["abilities"][index]["visual"]["effects"][0];
        action["radius"] = json!(0);
        action["speed"] = json!(240);
        action["gravity"] = json!(0);
        action["material"] = json!("Gold");
        b.edit(doc).unwrap();
        let mut g = arena(&b, 0, index, Kind::Water, 0).unwrap();
        let aim = g.origin + v(80., 49.);
        g.world.rect(38, 30, 1, 40, WALL);
        let mob = Monster::new(Species::Ox, v(51., 49.));
        let hp = mob.hp;
        g.wildlife.mobs.push(mob);
        g.cast_with(Some(aim), &b.rules);
        assert_eq!(g.powers.bolts.len(), 1);
        g.move_bolts();
        assert_eq!(g.powers.bolts.len(), 1);
        for _ in 0..6 {
            g.move_bolts()
        }
        assert!(g.powers.bolts.is_empty());
        assert_eq!(g.wildlife.mobs[0].hp, hp);
        assert!(g
            .world
            .p
            .iter()
            .any(|p| p.kind == Kind::Gold && p.p.x < 38.));
        assert!(!g
            .world
            .p
            .iter()
            .any(|p| p.kind == Kind::Gold && p.p.x >= 39.));
        g.world.rect(38, 30, 1, 40, AIR);
        g.world.p.clear();
        for _ in 0..30 {
            g.cast_with(Some(aim), &b.rules)
        }
        for _ in 0..10 {
            g.move_bolts()
        }
        assert_eq!(g.wildlife.mobs[0].hp, hp - 15);
        assert!(g.powers.bolts.is_empty());
    }
    #[test]
    fn range_freezes_water_and_damage_triggers_guard() {
        let b = draft();
        let mut g = arena(&b, 0, 3, Kind::Water, 0).unwrap();
        let target = g.origin + v(72., 94.);
        g.advance_local(
            Input {
                aim: Some(target),
                ..Default::default()
            },
            &b.rules,
        );
        assert_eq!(g.powers.bolts.len(), 1);
        for _ in 0..55 {
            g.advance_local(Input::default(), &b.rules)
        }
        assert!(g.powers.bolts.is_empty());
        assert!(g.world.p.iter().filter(|q| q.kind == Kind::Snow).count() > 8);
        let mut g = arena(&b, 1, 3, Kind::Water, 0).unwrap();
        g.wildlife.shots.push(Shot::incoming(
            g.pos - g.origin - v(0., 5.),
            V::ZERO,
            Kind::Fire,
            10,
        ));
        g.advance_local(Input::default(), &b.rules);
        assert_eq!((g.health, g.grace), (60, 90));
        assert_eq!(g.powers.event("second_wind").unwrap().timer, 180);
        assert!(g.world.p.iter().any(|q| q.kind == Kind::Glow));
    }
    #[test]
    fn role_limits_apply_to_both_visual_and_scripted_projectiles() {
        let mut b = draft();
        let mut doc = b.doc.clone();
        doc["events"][3]["visual"]["effects"][0] =
            doc["abilities"][3]["visual"]["effects"][0].clone();
        assert!(b.edit(doc).is_err());
        let mut doc = b.doc.clone();
        doc["abilities"][3]["visual"]["effects"][0]["speed"] = json!(241);
        assert!(b.edit(doc).is_err());
        let director =
            Director::compile(r#"fn ball(){this.projectile("Water",90,40,5,0,12,60);}"#).unwrap();
        assert!(director.check("ball", Role::Ability).is_ok());
        assert!(director.check("ball", Role::Event).is_err());
        assert!(director.check("ball", Role::Creature).is_err());
    }
}
