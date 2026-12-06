//! The tooltips of the buttons that show no name: the sliders button, the view switch, the
//! filter opener and each row's "..." button, and "Check now" for its shortcut. The timing is the
//! shared `tooltip::Tooltip` the shell keeps; the bubble is the shared `Bubble::tip_shortcut`.
use crate::vm::{Hit, Layout, View};
use mdshared_ui::gfx::{Painter, Rect};
use mdshared_ui::overlay::Bubble;
use mdshared_ui::theme::Palette;
use mdshared_ui::tooltip::Over;

/// The name and the shortcut a control's tip shows, or None for a control with none (its label
/// says what it is, and it has no shortcut to tell).
pub fn tip_for(hit: Hit) -> Option<(&'static str, &'static str)> {
    Some(match hit {
        Hit::Settings => ("Settings", ""),
        Hit::Menu(_) => ("More options", "Shift+F10"),
        Hit::CheckNow => ("Check for updates", "Ctrl+R"),
        Hit::FilterOpen => ("Filter apps", "Ctrl+F"),
        Hit::FilterClear => ("Clear filter", "Esc"),
        Hit::ViewSwitch(View::List) => ("List", ""),
        Hit::ViewSwitch(View::Large) => ("Large tiles", ""),
        Hit::ViewSwitch(View::Small) => ("Small tiles", ""),
        _ => return None,
    })
}

/// The control under the pointer with a tip, for the shared timing: its name and where it was
/// drawn in `lay`.
pub fn over(lay: &Layout, hit: Hit) -> Option<Over<Hit>> {
    let (label, _) = tip_for(hit)?;
    let anchor = lay.hits.iter().rev().find(|(_, h)| *h == hit)?.0;
    Some(Over {
        key: hit,
        text: label.to_string(),
        anchor,
    })
}

/// Draws the tip of `hit`, under the control (above it at the window's bottom), in a `w` x `h`
/// window. Nothing for a control with no tip.
pub fn draw(p: &mut Painter, pal: &Palette, hit: Hit, anchor: Rect, w: f32, h: f32) {
    if let Some((label, shortcut)) = tip_for(hit) {
        Bubble::tip_shortcut(p, label, shortcut, anchor, w, h).draw(p, pal);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buttons_with_no_name_have_a_tip_and_the_rest_none() {
        assert_eq!(tip_for(Hit::Settings), Some(("Settings", "")));
        assert_eq!(tip_for(Hit::Menu(3)), Some(("More options", "Shift+F10")));
        assert_eq!(tip_for(Hit::CheckNow).map(|t| t.1), Some("Ctrl+R"));
        assert_eq!(tip_for(Hit::FilterOpen).map(|t| t.1), Some("Ctrl+F"));
        for v in [View::List, View::Large, View::Small] {
            assert!(tip_for(Hit::ViewSwitch(v)).is_some());
        }
        for h in [
            Hit::None,
            Hit::Row(0),
            Hit::Filter,
            Hit::UpdateAll,
            Hit::Drag,
        ] {
            assert_eq!(tip_for(h), None, "{h:?}");
        }
    }

    #[test]
    fn a_tip_is_anchored_on_the_drawn_control() {
        let r = Rect::new(10.0, 20.0, 32.0, 32.0);
        let lay = Layout {
            hits: vec![
                (r, Hit::Settings),
                (Rect::new(0.0, 0.0, 5.0, 5.0), Hit::Row(0)),
            ],
            ..Default::default()
        };
        let o = over(&lay, Hit::Settings).unwrap();
        assert_eq!(o.anchor, r);
        assert_eq!(o.text, "Settings");
        assert!(over(&lay, Hit::Row(0)).is_none(), "no tip");
        assert!(over(&lay, Hit::CheckNow).is_none(), "not drawn");
    }
}
