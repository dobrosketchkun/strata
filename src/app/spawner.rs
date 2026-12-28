//! Place one live creature at a time without clearing terrain or replacing actors.
use super::*;
use crate::{
    entities::{Attack, Creature},
    monsters::Monster,
};

fn clear(g: &Mine, def: &Creature, pos: V) -> Result<(), &'static str> {
    let h = def.skin.half();
    if (g.pos - g.origin - v(0., 5.) - pos)
        .abs()
        .cmplt(h + v(3., 5.))
        .all()
    {
        return Err("Move away from the miner");
    }
    if g.wildlife
        .mobs
        .iter()
        .any(|m| (m.pos - pos).abs().cmplt(h + m.kind.half()).all())
    {
        return Err("Another creature is here");
    }
    let (x, y) = cell(pos - h);
    let (right, bottom) = cell(pos + h);
    for j in y..bottom {
        for i in x..right {
            if g.world.at((i, j)) != AIR || g.world.rigid.occupied(center((i, j))) {
                return Err("Choose open space");
            }
        }
    }
    Ok(())
}

pub(super) struct Picker {
    index: usize,
    texture: Texture2D,
}

impl Picker {
    pub fn new() -> Self {
        let index = entities::catalog()
            .get("Seeder")
            .map_or(0, |c| c.index as usize);
        Self {
            index,
            texture: Self::sprite(index),
        }
    }
    fn sprite(index: usize) -> Texture2D {
        let mut canvas = Canvas::new((36, 36));
        let mob = Monster::spawn(&entities::catalog().creatures[index], V::ZERO);
        canvas.creature(&mob, (18, 18));
        let mut image = canvas.image();
        for rgba in image.bytes.as_chunks_mut::<4>().0 {
            if rgba[..3] == [0, 0, 0] {
                rgba[3] = 0;
            }
        }
        let tex = Texture2D::from_image(&image);
        tex.set_filter(FilterMode::Nearest);
        tex
    }
    fn icon(&self, p: V, scale: f32) {
        let r = 18. * scale;
        draw_texture_ex(
            &self.texture,
            p.x - r,
            p.y - r,
            WHITE,
            DrawTextureParams {
                dest_size: Some(V::splat(2. * r)),
                ..Default::default()
            },
        );
    }
    pub fn draw(&mut self, g: &mut Mine, m: V) -> bool {
        let defs = &entities::catalog().creatures;
        panel(Rect::new(0., 648., 1152., 68.), PANEL);
        let prev = button(Rect::new(14., 662., 40., 40.), "<", false, m);
        let next = button(Rect::new(318., 662., 40., 40.), ">", false, m);
        if prev || next {
            self.index = (self.index + if next { 1 } else { defs.len() - 1 }) % defs.len();
            self.texture = Self::sprite(self.index);
        }
        let def = &defs[self.index];
        let mut hint = "Click open space to place a creature. Done resumes the view.";
        if point_in(m, xy(DISPLAY)) {
            let offset = g.viewport() - g.origin;
            let p = (offset + g.zoom.pixel(m)).round();
            let pos = (p - offset) * g.zoom.scale() as f32;
            let half = def.skin.half() * g.zoom.scale() as f32;
            let valid = clear(g, def, p);
            self.icon(pos, g.zoom.scale() as f32);
            draw_rectangle_lines(
                pos.x - half.x - 3.,
                pos.y - half.y - 3.,
                half.x * 2. + 6.,
                half.y * 2. + 6.,
                2.,
                if valid.is_ok() {
                    color(TEAL)
                } else {
                    color(AMBER)
                },
            );
            if let Err(e) = valid {
                hint = e;
            } else if is_mouse_button_pressed(MouseButton::Left) {
                g.wildlife.mobs.push(Monster::spawn(def, p));
                hint = "Placed. Click elsewhere for another copy.";
            }
        }
        self.icon(v(94., 682.), 2.);
        fit(&def.name, Rect::new(118., 654., 195., 30.), 20, LIGHT);
        fit(
            &format!("Creature {} / {}", self.index + 1, defs.len()),
            Rect::new(118., 684., 195., 24.),
            15,
            DIM,
        );
        let attack = match def.attack {
            Attack::Dash { smash: true, .. } => "Charge".to_string(),
            Attack::Dash { .. } => "Dash".to_string(),
            Attack::Volley {
                count, material, ..
            } => format!("{count} x {}", material.material().name),
        };
        let motion = if def.flies { "Flying" } else { "Ground" };
        fit(
            &format!(
                "{motion}    /    {} HP    /    {attack}    /    {} damage{}",
                def.health,
                def.damage,
                def.brain
                    .as_ref()
                    .map_or_else(String::new, |name| format!("    /    {name}"))
            ),
            Rect::new(374., 653., 630., 29.),
            18,
            TEAL,
        );
        fit(hint, Rect::new(374., 684., 630., 23.), 16, LIGHT);
        button(Rect::new(1022., 662., 115., 40.), "Done", true, m)
            || is_mouse_button_pressed(MouseButton::Right)
            || is_key_pressed(KeyCode::Escape)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn placement_protects_miner_terrain_props_and_other_creatures() {
        let mut g = Mine::new(37);
        let def = entities::catalog().get("Seeder").unwrap();
        assert!(clear(&g, def, g.pos - g.origin - v(0., 5.)).is_err());
        g.world = world::World::new((90, 90), 37);
        g.wildlife.mobs.clear();
        let pos = v(40., 40.);
        assert!(clear(&g, def, pos).is_ok());
        g.world.set((39, 40), ROCK);
        assert!(clear(&g, def, pos).is_err());
        g.world.set((39, 40), AIR);
        g.wildlife.mobs.push(Monster::spawn(def, pos));
        assert!(clear(&g, def, pos).is_err());
        g.wildlife.mobs.clear();
        engine::props::Prop::Crate.spawn(&mut g.world, pos);
        assert!(clear(&g, def, pos).is_err());
    }
}
