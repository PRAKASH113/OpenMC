//! The game's one button style.
//!
//! [`button`] builds a button's look; [`style_buttons`] keeps its colours in
//! step with the mouse. What clicking it *does* is the screen's business: a
//! screen spawns this bundle together with its own marker component and
//! observes the [`Activate`] event Bevy's button widget sends when that
//! entity is clicked, so this module never has to know about states,
//! screens, or actions.

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::Pressed;
// Named in full: the prelude still carries a deprecated `Button` of its own.
use bevy::ui_widgets::Button as ButtonWidget;

/// Sent to a button's entity when it is clicked (pressed and released on the
/// same button) or activated from the keyboard. Re-exported so a screen
/// needs only `ui` to build a button and react to it.
pub(crate) use bevy::ui_widgets::Activate;

use super::theme;

/// What kind of action a button stands for, which picks its colours.
///
/// Named for meaning, not appearance, so a screen asks for "the main action"
/// and the palette stays one decision made here.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ButtonKind {
    /// The one thing a screen is mostly for — Play. In the accent green.
    Primary,
    /// Moving around the menus — Settings, Back.
    Secondary,
    /// Leaving something behind for good — exiting a world.
    Danger,
}

/// How the mouse is touching a button right now.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Touch {
    /// Not at all.
    None,
    /// The pointer is over it.
    Hovered,
    /// A mouse button is held down on it.
    Pressed,
}

impl Touch {
    /// Pressed wins over hovered: a held button stays in its pressed look
    /// even if the pointer slides off it before release.
    fn of(hovered: bool, pressed: bool) -> Self {
        match (pressed, hovered) {
            (true, _) => Self::Pressed,
            (false, true) => Self::Hovered,
            (false, false) => Self::None,
        }
    }
}

/// A button's colours for each way the mouse can be touching it.
struct Palette {
    idle: Color,
    hovered: Color,
    pressed: Color,
    border: Color,
}

impl ButtonKind {
    fn palette(self) -> Palette {
        match self {
            Self::Primary => Palette {
                idle: theme::ACCENT,
                hovered: Color::srgb(0.31, 0.75, 0.31),
                pressed: Color::srgb(0.18, 0.48, 0.18),
                border: Color::srgb(0.45, 0.85, 0.45),
            },
            Self::Secondary => Palette {
                idle: Color::srgba(0.16, 0.19, 0.27, 0.92),
                hovered: Color::srgba(0.23, 0.27, 0.38, 0.95),
                pressed: Color::srgba(0.11, 0.13, 0.19, 0.95),
                border: Color::srgba(0.94, 0.95, 0.91, 0.18),
            },
            Self::Danger => Palette {
                idle: Color::srgb(0.46, 0.17, 0.17),
                hovered: Color::srgb(0.60, 0.23, 0.23),
                pressed: Color::srgb(0.34, 0.12, 0.12),
                border: Color::srgb(0.78, 0.38, 0.38),
            },
        }
    }
}

const WIDTH: f32 = 300.0;
const HEIGHT: f32 = 58.0;
const CORNER_RADIUS: f32 = 10.0;
const BORDER_WIDTH: f32 = 2.0;

/// A button reading `label`, coloured for `kind`.
///
/// Spawn it as a child of a screen's layout, *together with* the screen's own
/// marker for what pressing it does — this bundle carries only the look.
/// `label` is `'static` because every label is a literal, and it keeps the
/// returned bundle free of any borrowed lifetime.
pub(crate) fn button(label: &'static str, kind: ButtonKind) -> impl Bundle {
    let (background, border) = colours(kind, Touch::None);
    (
        ButtonWidget,
        // Asks Bevy to keep a hover flag on this entity up to date.
        Hovered::default(),
        kind,
        Node {
            width: Val::Px(WIDTH),
            height: Val::Px(HEIGHT),
            border: UiRect::all(Val::Px(BORDER_WIDTH)),
            border_radius: BorderRadius::all(Val::Px(CORNER_RADIUS)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(background),
        BorderColor::all(border),
        BoxShadow::new(
            Color::srgba(0.0, 0.0, 0.0, 0.35),
            Val::Px(0.0),
            Val::Px(4.0),
            Val::Px(0.0),
            Val::Px(10.0),
        ),
        children![(
            Text::new(label),
            TextFont {
                font_size: FontSize::Px(theme::BUTTON_TEXT_SIZE),
                ..default()
            },
            TextColor(theme::TEXT),
        )],
    )
}

/// A button the mouse started hovering, stopped hovering, or pressed since
/// [`style_buttons`] last ran. Releasing is the one change a filter can't
/// see — the `Pressed` marker is removed — so that comes separately.
type ButtonTouched = (With<ButtonKind>, Or<(Changed<Hovered>, Added<Pressed>)>);

/// What [`style_buttons`] reads and recolours on one button.
type ButtonLook = (
    &'static Hovered,
    Has<Pressed>,
    &'static ButtonKind,
    &'static mut BackgroundColor,
    &'static mut BorderColor,
);

/// Recolours every button the mouse started or stopped touching this frame.
///
/// Driven by change filters, so it costs nothing on the far more common
/// frame where the mouse isn't touching any button.
pub(super) fn style_buttons(
    touched: Query<Entity, ButtonTouched>,
    mut released: RemovedComponents<Pressed>,
    mut buttons: Query<ButtonLook>,
) {
    for entity in touched.iter().chain(released.read()) {
        // A released button may already be gone: clicking Play despawns the
        // whole menu.
        let Ok((hovered, pressed, kind, mut background, mut border)) = buttons.get_mut(entity)
        else {
            continue;
        };
        let (fill, edge) = colours(*kind, Touch::of(hovered.get(), pressed));
        background.0 = fill;
        *border = BorderColor::all(edge);
    }
}

/// The fill and border a `kind` of button shows for `touch`. The border
/// lights up to the text colour under the mouse, so whichever button you're
/// about to click is unmistakable.
fn colours(kind: ButtonKind, touch: Touch) -> (Color, Color) {
    let palette = kind.palette();
    match touch {
        Touch::None => (palette.idle, palette.border),
        Touch::Hovered => (palette.hovered, theme::TEXT),
        Touch::Pressed => (palette.pressed, theme::TEXT),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [ButtonKind; 3] = [
        ButtonKind::Primary,
        ButtonKind::Secondary,
        ButtonKind::Danger,
    ];

    #[test]
    fn every_kind_looks_different_for_each_touch() {
        for kind in KINDS {
            let (idle, _) = colours(kind, Touch::None);
            let (hovered, _) = colours(kind, Touch::Hovered);
            let (pressed, _) = colours(kind, Touch::Pressed);
            assert_ne!(idle, hovered, "{kind:?}: hover doesn't change the fill");
            assert_ne!(hovered, pressed, "{kind:?}: press doesn't change the fill");
            assert_ne!(idle, pressed, "{kind:?}: press looks like idle");
        }
    }

    #[test]
    fn the_border_lights_up_only_under_the_mouse() {
        for kind in KINDS {
            let (_, idle) = colours(kind, Touch::None);
            assert_ne!(idle, theme::TEXT, "{kind:?}: idle border already lit");
            assert_eq!(colours(kind, Touch::Hovered).1, theme::TEXT);
            assert_eq!(colours(kind, Touch::Pressed).1, theme::TEXT);
        }
    }

    #[test]
    fn a_held_button_stays_pressed_whether_or_not_the_pointer_is_still_on_it() {
        assert_eq!(Touch::of(true, true), Touch::Pressed);
        assert_eq!(Touch::of(false, true), Touch::Pressed);
        assert_eq!(Touch::of(true, false), Touch::Hovered);
        assert_eq!(Touch::of(false, false), Touch::None);
    }

    #[test]
    fn the_three_kinds_are_told_apart_at_rest() {
        let idle = KINDS.map(|kind| colours(kind, Touch::None).0);
        assert_ne!(idle[0], idle[1]);
        assert_ne!(idle[1], idle[2]);
        assert_ne!(idle[0], idle[2]);
    }
}
