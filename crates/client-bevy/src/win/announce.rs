// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! News banner: one line across the upper middle of the screen for things
//! everyone should hear (an Omen has risen, a deed is done). Lines queue, so
//! two at once are both read.

use bevy::prelude::*;

use super::{WinState, GOLD};

/// Seconds a line stays up.
pub const SHOW_SECS: f32 = 5.0;

/// Opacity with `left` seconds to go.
pub fn alpha(left: f32) -> f32 {
    ((SHOW_SECS - left) / 0.3).clamp(0.0, 1.0).min(left.clamp(0.0, 1.0))
}

#[derive(Component)]
pub(crate) struct News;
#[derive(Component)]
pub(crate) struct NewsText;

pub(crate) fn spawn(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Percent(23.0),
                left: Val::Px(0.0),
                width: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Visibility::Hidden,
            News,
        ))
        .with_children(|c| {
            c.spawn((
                Node { padding: UiRect::axes(Val::Px(26.0), Val::Px(7.0)), max_width: Val::Percent(70.0), ..default() },
                BackgroundColor(Color::srgba(0.03, 0.03, 0.05, 0.72)),
            ))
            .with_children(|b| {
                b.spawn((Text::new(""), TextFont { font_size: 20.0, ..default() }, TextColor(GOLD), NewsText));
            });
        });
}

#[allow(clippy::type_complexity)]
pub(crate) fn update(
    time: Res<Time>,
    mut st: ResMut<WinState>,
    mut root: Query<&mut Visibility, With<News>>,
    mut line: Query<(&mut Text, &mut TextColor), With<NewsText>>,
    mut plate: Query<&mut BackgroundColor>,
    parents: Query<&Parent, With<NewsText>>,
) {
    let Ok(mut vis) = root.get_single_mut() else { return };
    let Some((words, left)) = st.news.front().cloned() else {
        if *vis != Visibility::Hidden {
            *vis = Visibility::Hidden;
        }
        return;
    };
    *vis = Visibility::Inherited;
    let left = left - time.delta_secs().min(0.1);
    if let Ok((mut t, mut c)) = line.get_single_mut() {
        if **t != words {
            **t = words;
        }
        c.0 = GOLD.with_alpha(alpha(left));
    }
    if let Some(mut bg) = parents.get_single().ok().and_then(|p| plate.get_mut(p.get()).ok()) {
        bg.0 = bg.0.with_alpha(0.72 * alpha(left));
    }
    if left <= 0.0 {
        st.news.pop_front();
    } else if let Some(n) = st.news.front_mut() {
        n.1 = left;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn news_fades_in_and_out() {
        assert_eq!(alpha(SHOW_SECS), 0.0);
        assert_eq!(alpha(3.0), 1.0);
        assert_eq!(alpha(0.0), 0.0);
    }
}
