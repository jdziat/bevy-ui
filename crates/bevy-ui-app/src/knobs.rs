//! The kit's look knobs (motion lengths, window shape, glass material) for a resolved look.

use bevy_ui_core::look::Look;
use bevy_ui_core::usertheme::{self, EaseKind, ResolvedUser};
use bevy_ui_kit::motion::{Ease, LookKnobs, ShadowKnob};

/// The knobs of `look`: the kit's defaults, with whatever its user theme sets laid on. The kit holds every value to its bounds.
pub fn look_knobs(look: &Look) -> LookKnobs {
    knobs_for(look.user.as_ref(), look.tokens.macos_glass)
}

/// `look_knobs` from its two inputs.
pub fn knobs_for(user: Option<&ResolvedUser>, glass_base: bool) -> LookKnobs {
    let mut k = LookKnobs {
        glass_base,
        ..LookKnobs::default()
    };
    let Some(u) = user else {
        return k;
    };
    let m = &u.motion;
    if let Some(v) = m.hover_ms {
        k.hover_ms = v as f32;
    }
    if let Some(v) = m.press_ms {
        k.press_ms = v as f32;
    }
    if let Some(v) = m.popover_ms {
        k.popover_ms = v as f32;
    }
    if let Some(v) = m.select_ms {
        k.select_ms = v as f32;
    }
    if let Some(e) = m.ease {
        k.ease = match e {
            EaseKind::Linear => Ease::Linear,
            EaseKind::OutCubic => Ease::OutCubic,
        };
    }
    if let Some(v) = m.spring_omega {
        k.spring_omega = v;
    }
    if let Some(v) = u.window.radius {
        k.window_radius = v;
    }
    if let Some(v) = u.window.hairline_alpha {
        k.hairline_alpha = v as f32 / 255.0_f32;
    }
    let ma = &u.material;
    if let Some(v) = ma.ground_strength {
        k.ground_strength = v;
    }
    k.blob_alpha = ma.blobs.map(|b| [b[0].alpha, b[1].alpha, b[2].alpha]);
    k.sidebar_alpha = ma.sidebar_alpha;
    k.capsule_alpha = ma.capsule_alpha;
    let sh = |s: Option<usertheme::ShadowKnob>| {
        s.map(|s| ShadowKnob {
            blur: s.blur,
            y: s.y,
            alpha: s.alpha,
        })
    };
    k.card_shadow = sh(ma.card_shadow);
    k.popover_shadow = sh(ma.popover_shadow);
    k.alert_shadow = sh(ma.alert_shadow);
    k
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_user_theme_is_the_kits_default() {
        assert_eq!(knobs_for(None, false), LookKnobs::default());
    }

    #[test]
    fn a_themes_motion_lengths_come_through() {
        let file = br#"{"format":1,"id":"slow","extends":"dark","motion":{"hover_ms":300}}"#;
        let set =
            bevy_ui_core::usertheme::ThemeSet::from_files(&[("slow.json".into(), file.to_vec())]);
        let u = set.resolve("slow").unwrap();
        assert_eq!(knobs_for(Some(&u), false).hover_ms, 300.0);
    }
}
