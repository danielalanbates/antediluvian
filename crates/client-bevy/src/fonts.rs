// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! The game's lettering: Alegreya Sans (SIL Open Font License, see
//! `assets/fonts/OFL.txt`), a humanist face with a calligraphic hand.
//!
//! It replaces Bevy's built-in terminal font at the default handle, so every
//! text in the client changes without naming a font. Two rules live here so
//! no call site repeats them:
//! * the face has a small x-height, so every size is scaled up once;
//! * headings (`HEADING` and up) use the bold cut.

use bevy::prelude::*;

const SCALE: f32 = 1.16;
const HEADING: f32 = 17.0;

#[derive(Resource)]
pub struct Faces {
    bold: Handle<Font>,
}

/// The rendered size this module gave a text, so a change made by other code
/// (a banner that grows, say) is told apart from our own.
#[derive(Component)]
pub struct Fitted(f32);

pub struct FontsPlugin;

impl Plugin for FontsPlugin {
    fn build(&self, app: &mut App) {
        let load = |bytes: &[u8]| Font::try_from_bytes(bytes.to_vec()).expect("bundled font parses");
        let mut fonts = app.world_mut().resource_mut::<Assets<Font>>();
        fonts.insert(
            &Handle::<Font>::default(),
            load(include_bytes!("../../../assets/fonts/AlegreyaSans-Medium.otf")),
        );
        let bold = fonts.add(load(include_bytes!("../../../assets/fonts/AlegreyaSans-Bold.otf")));
        app.insert_resource(Faces { bold })
            .add_systems(PostUpdate, fit.before(bevy::ui::UiSystem::Prepare));
    }
}

fn fit(
    mut commands: Commands,
    faces: Res<Faces>,
    mut texts: Query<(Entity, &mut TextFont, Option<&Fitted>), Changed<TextFont>>,
) {
    for (e, mut f, done) in &mut texts {
        if done.is_some_and(|d| d.0 == f.font_size) {
            continue;
        }
        if f.font_size >= HEADING && f.font == Handle::default() {
            f.font = faces.bold.clone();
        }
        f.font_size = (f.font_size * SCALE).round();
        commands.entity(e).try_insert(Fitted(f.font_size));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut a = App::new();
        a.insert_resource(Faces { bold: Handle::weak_from_u128(7) }).add_systems(Update, fit);
        a
    }

    #[test]
    fn a_text_is_scaled_once_and_headings_are_bold() {
        let mut a = app();
        let small = a.world_mut().spawn(TextFont { font_size: 12.0, ..default() }).id();
        let big = a.world_mut().spawn(TextFont { font_size: 20.0, ..default() }).id();
        for _ in 0..4 {
            a.update();
        }
        let f = |a: &App, e| a.world().get::<TextFont>(e).unwrap().clone();
        assert_eq!(f(&a, small).font_size, 14.0, "scaled once, not every frame");
        assert_eq!(f(&a, small).font, Handle::default());
        assert_eq!(f(&a, big).font, Handle::weak_from_u128(7));
        // A later change by other code is scaled again.
        a.world_mut().get_mut::<TextFont>(small).unwrap().font_size = 10.0;
        a.update();
        a.update();
        assert_eq!(f(&a, small).font_size, 12.0);
    }

    #[test]
    fn the_bundled_faces_parse() {
        for b in [
            include_bytes!("../../../assets/fonts/AlegreyaSans-Medium.otf").as_slice(),
            include_bytes!("../../../assets/fonts/AlegreyaSans-Bold.otf").as_slice(),
        ] {
            assert!(Font::try_from_bytes(b.to_vec()).is_ok());
        }
    }
}
