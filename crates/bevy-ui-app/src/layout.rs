//! Layout values an app wants kept between runs: the width of each sidebar and whether it is collapsed.
//!
//! An app asks for a sidebar by name (`UiLayout::sidebar("main", 268.0)`) and draws with the state it gets back; the plugin writes
//! `layout.json` beside `window.json` a moment after the last change and reads it at start. A damaged file is the defaults.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use bevy::prelude::*;
use bevy_ui_kit::sidebar::SidebarState;
use serde_json::{Value, json};

pub const FILE: &str = "layout.json";
/// How long after the last change the file is written.
pub const SETTLE: f32 = 0.5;

#[derive(Resource, Default, Clone, Debug, PartialEq)]
pub struct UiLayout {
    sidebars: BTreeMap<String, SidebarState>,
}

impl UiLayout {
    /// The named sidebar's state, created at `default_width` the first time.
    pub fn sidebar(&mut self, name: &str, default_width: f32) -> &mut SidebarState {
        self.sidebars
            .entry(name.to_string())
            .or_insert_with(|| SidebarState::new(default_width))
    }

    pub fn to_json(&self) -> String {
        let sidebars: serde_json::Map<String, Value> = self
            .sidebars
            .iter()
            .map(|(k, s)| {
                (
                    k.clone(),
                    json!({"width": s.width, "collapsed": s.collapsed}),
                )
            })
            .collect();
        serde_json::to_string_pretty(&json!({"version": 1, "sidebars": sidebars}))
            .unwrap_or_else(|_| "{}".into())
    }

    /// Read a saved file. A value that is missing or the wrong type is left out (the app's default applies); a width is held to a sane range.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| format!("not JSON: {e}"))?;
        let o = v.as_object().ok_or("not a JSON object")?;
        if o.get("version")
            .and_then(Value::as_u64)
            .ok_or("no version field")?
            > 1
        {
            return Err("a newer file".into());
        }
        let mut out = Self::default();
        if let Some(map) = o.get("sidebars").and_then(Value::as_object) {
            for (name, s) in map {
                let width = s
                    .get("width")
                    .and_then(Value::as_f64)
                    .filter(|w| w.is_finite());
                let Some(width) = width else { continue };
                out.sidebars.insert(
                    name.clone(),
                    SidebarState {
                        width: (width as f32).clamp(0.0, 2000.0),
                        collapsed: s.get("collapsed").and_then(Value::as_bool).unwrap_or(false),
                    },
                );
            }
        }
        Ok(out)
    }
}

pub fn file_for(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

pub fn load(dir: &Path) -> UiLayout {
    let path = file_for(dir);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return UiLayout::default();
    };
    match UiLayout::from_json(&text) {
        Ok(l) => l,
        Err(_) => {
            let _ = std::fs::rename(&path, path.with_extension("json.bad"));
            UiLayout::default()
        }
    }
}

pub fn save(dir: &Path, layout: &UiLayout) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let path = file_for(dir);
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, layout.to_json())?;
    std::fs::rename(tmp, path)
}

/// Where the layout is kept, what is on disk, and the last value seen with the time it changed.
#[derive(Resource)]
pub(crate) struct LayoutStore {
    pub dir: Option<PathBuf>,
    /// What was last written (or read at start).
    pub last: UiLayout,
    /// The value seen last frame and when it last differed from the frame before it.
    pub observed: UiLayout,
    pub changed_at: f32,
}

/// Write the layout `SETTLE` seconds (of wall time) after its *value* stopped changing. The real clock, not the app's: an idle window
/// updates rarely (an unfocused one every couple of seconds) and Bevy's own clock caps each step at a quarter second, so a settle
/// measured on it would take several times as long as it says. Compared by value, not by change flag: an app asks for a
/// sidebar by name every frame (a mutable access), which marks the resource changed whether or not anything did.
pub(crate) fn persist(
    time: Res<Time<Real>>,
    layout: Res<UiLayout>,
    mut store: ResMut<LayoutStore>,
    mut redraw: MessageWriter<bevy::window::RequestRedraw>,
) {
    let Some(dir) = store.dir.clone() else {
        return;
    };
    let now = time.elapsed_secs();
    if *layout != store.observed {
        store.observed = layout.clone();
        store.changed_at = now;
    }
    if *layout != store.last && now - store.changed_at >= SETTLE {
        if let Err(e) = save(&dir, &layout) {
            warn!(
                "bevy-ui: could not save the layout in {}: {e}",
                dir.display()
            );
        }
        store.last = layout.clone();
    }
    // Something is waiting to be written: ask for another frame, so it is written when it is due and not at the next idle tick (an
    // unfocused window idles for seconds).
    if *layout != store.last {
        redraw.write(bevy::window::RequestRedraw);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_named_sidebar_is_created_once_at_its_default_and_then_kept() {
        let mut l = UiLayout::default();
        assert_eq!(l.sidebar("main", 268.0).width, 268.0);
        l.sidebar("main", 999.0).width = 300.0;
        assert_eq!(
            l.sidebar("main", 268.0).width,
            300.0,
            "the default is only for the first ask"
        );
        assert_eq!(l.sidebar("inspector", 240.0).width, 240.0);
    }

    #[test]
    fn the_file_round_trips_and_a_bad_value_is_left_out() {
        let mut l = UiLayout::default();
        *l.sidebar("main", 268.0) = SidebarState {
            width: 312.0,
            collapsed: true,
        };
        l.sidebar("inspector", 240.0);
        assert_eq!(UiLayout::from_json(&l.to_json()), Ok(l.clone()));
        let odd = UiLayout::from_json(r#"{"version":1,"sidebars":{"a":{"width":"wide"},"b":{"width":9999},"c":{"width":250,"collapsed":"yes"}}}"#).unwrap();
        assert!(!odd.sidebars.contains_key("a"), "no width, no entry");
        assert_eq!(odd.sidebars["b"].width, 2000.0, "held to a range");
        assert!(!odd.sidebars["c"].collapsed, "a bad flag is false");
        assert!(UiLayout::from_json("{}").is_err() && UiLayout::from_json("[1]").is_err());
    }

    #[test]
    fn save_then_load_and_a_damaged_file_is_the_default() {
        let d = std::env::temp_dir().join(format!("bevy-ui-layout-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let mut l = UiLayout::default();
        l.sidebar("main", 268.0).width = 301.0;
        save(&d, &l).unwrap();
        assert_eq!(load(&d), l);
        std::fs::write(file_for(&d), "{ nope").unwrap();
        assert_eq!(load(&d), UiLayout::default());
        assert!(d.join("layout.json.bad").exists());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn the_system_writes_after_the_settle_time_and_not_before() {
        let d = std::env::temp_dir().join(format!("bevy-ui-layout-sys-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let mut app = App::new();
        app.add_message::<bevy::window::RequestRedraw>()
            .insert_resource(Time::<Real>::default())
            .insert_resource(UiLayout::default())
            .insert_resource(LayoutStore {
                dir: Some(d.clone()),
                last: UiLayout::default(),
                observed: UiLayout::default(),
                changed_at: 0.0,
            })
            .add_systems(Update, persist);
        app.world_mut()
            .resource_mut::<UiLayout>()
            .sidebar("main", 268.0)
            .width = 290.0;
        app.update();
        assert!(!file_for(&d).exists(), "not written the frame it changed");
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(std::time::Duration::from_secs_f32(SETTLE + 0.1));
        app.update();
        assert_eq!(load(&d).sidebars["main"].width, 290.0);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn touching_the_resource_every_frame_does_not_postpone_the_save() {
        // The shell asks `layout.sidebar("main", ..)` (a mutable access) every frame. That is not a change.
        let d = std::env::temp_dir().join(format!("bevy-ui-layout-touch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let mut app = App::new();
        app.add_message::<bevy::window::RequestRedraw>()
            .insert_resource(Time::<Real>::default())
            .insert_resource(UiLayout::default())
            .insert_resource(LayoutStore {
                dir: Some(d.clone()),
                last: UiLayout::default(),
                observed: UiLayout::default(),
                changed_at: 0.0,
            })
            .add_systems(Update, persist);
        app.world_mut()
            .resource_mut::<UiLayout>()
            .sidebar("main", 268.0)
            .width = 300.0;
        for _ in 0..8 {
            app.world_mut()
                .resource_mut::<Time<Real>>()
                .advance_by(std::time::Duration::from_millis(100));
            let _ = app
                .world_mut()
                .resource_mut::<UiLayout>()
                .sidebar("main", 268.0);
            app.update();
        }
        assert_eq!(
            load(&d).sidebars["main"].width,
            300.0,
            "saved although the resource was touched every frame"
        );
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_value_that_keeps_changing_is_not_written_until_it_settles() {
        let d = std::env::temp_dir().join(format!("bevy-ui-layout-drag-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let mut app = App::new();
        app.add_message::<bevy::window::RequestRedraw>()
            .insert_resource(Time::<Real>::default())
            .insert_resource(UiLayout::default())
            .insert_resource(LayoutStore {
                dir: Some(d.clone()),
                last: UiLayout::default(),
                observed: UiLayout::default(),
                changed_at: 0.0,
            })
            .add_systems(Update, persist);
        for i in 0..6 {
            app.world_mut()
                .resource_mut::<Time<Real>>()
                .advance_by(std::time::Duration::from_millis(200));
            app.world_mut()
                .resource_mut::<UiLayout>()
                .sidebar("main", 268.0)
                .width = 270.0 + i as f32;
            app.update();
        }
        assert!(
            !file_for(&d).exists(),
            "still being dragged: nothing written"
        );
        for _ in 0..4 {
            app.world_mut()
                .resource_mut::<Time<Real>>()
                .advance_by(std::time::Duration::from_millis(200));
            app.update();
        }
        assert_eq!(load(&d).sidebars["main"].width, 275.0);
        let _ = std::fs::remove_dir_all(d);
    }
}
