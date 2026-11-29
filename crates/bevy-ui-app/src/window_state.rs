//! Remember the window: its size, where it was, and whether it was maximised, between runs.
//!
//! The file is `<config dir>/<app>/window.json`. It is read before the window is created and written a moment after the person
//! stops moving or resizing it (never on every frame). A damaged file is the default window, and the bad copy is kept as
//! `window.json.bad`. A saved position on a monitor that is gone would open the window off screen, so a position is used only when
//! the window would still be mostly visible on a monitor that exists ([`fit`]).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};

pub const FILE: &str = "window.json";
pub const DEFAULT_SIZE: (f32, f32) = (1100.0, 720.0);
/// Smaller than this and the window is not usable; a saved size below it is raised.
pub const MIN_SIZE: (f32, f32) = (360.0, 240.0);
/// How long after the last move or resize the state is written.
pub const SETTLE: Duration = Duration::from_millis(600);

const VERSION: u64 = 1;

/// A monitor in physical pixels, the unit of a Bevy window's position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Monitor {
    pub x: i32,
    pub y: i32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct State {
    /// The logical size the window had when it was not maximised.
    pub width: f32,
    pub height: f32,
    /// The top left corner, or `None` to let the window manager place it.
    pub position: Option<(i32, i32)>,
    pub maximised: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            width: DEFAULT_SIZE.0,
            height: DEFAULT_SIZE.1,
            position: None,
            maximised: false,
        }
    }
}

impl State {
    pub fn to_json(&self) -> String {
        let mut v = json!({
            "version": VERSION,
            "width": self.width,
            "height": self.height,
            "maximised": self.maximised,
        });
        if let Some((x, y)) = self.position {
            v["x"] = json!(x);
            v["y"] = json!(y);
        }
        serde_json::to_string_pretty(&v).unwrap_or_else(|_| "{}".into())
    }

    /// Read a saved file. `Err` says why it was refused. A field that is missing or of the wrong type takes its default; a size
    /// outside its range is held to it.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| format!("not JSON: {e}"))?;
        let o = v.as_object().ok_or("not a JSON object")?;
        let version = o
            .get("version")
            .and_then(Value::as_u64)
            .ok_or("no version field")?;
        if version > VERSION {
            return Err(format!("version {version} is newer than {VERSION}"));
        }
        let d = Self::default();
        let num = |k: &str| o.get(k).and_then(Value::as_f64).filter(|n| n.is_finite());
        let int = |k: &str| {
            o.get(k)
                .and_then(Value::as_i64)
                .and_then(|n| i32::try_from(n).ok())
        };
        Ok(Self {
            width: num("width").map_or(d.width, |n| (n as f32).clamp(MIN_SIZE.0, 16_000.0)),
            height: num("height").map_or(d.height, |n| (n as f32).clamp(MIN_SIZE.1, 16_000.0)),
            position: match (int("x"), int("y")) {
                (Some(x), Some(y)) => Some((x, y)),
                _ => None,
            },
            maximised: o.get("maximised").and_then(Value::as_bool).unwrap_or(false),
        })
    }

    /// The state with its position dropped when the window would not be mostly on one of `monitors`. `scale` is the window's scale
    /// factor (its logical size times it is its size in the monitors' physical pixels). With no monitor list (the window system has
    /// not given one yet) the position is kept only when it is plausible.
    pub fn fit(mut self, monitors: &[Monitor], scale: f32) -> Self {
        let Some((x, y)) = self.position else {
            return self;
        };
        let scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        let (ww, wh) = (self.width * scale, self.height * scale);
        let visible = |m: &Monitor| {
            let w = (x as f32 + ww).min(m.x as f32 + m.w) - (x as f32).max(m.x as f32);
            let h = (y as f32 + wh).min(m.y as f32 + m.h) - (y as f32).max(m.y as f32);
            w.max(0.0) * h.max(0.0) >= 0.5 * ww * wh
        };
        let ok = if monitors.is_empty() {
            x.abs() < 20_000 && y.abs() < 20_000
        } else {
            monitors.iter().any(visible)
        };
        if !ok {
            self.position = None;
        }
        self
    }
}

pub fn file_for(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

/// Read the file in `dir`. A missing file is the default. A damaged one is the default too, and is moved to `window.json.bad`.
pub fn load(dir: &Path) -> State {
    let path = file_for(dir);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return State::default();
    };
    match State::from_json(&text) {
        Ok(s) => s,
        Err(_) => {
            let _ = std::fs::rename(&path, path.with_extension("json.bad"));
            State::default()
        }
    }
}

/// Write the file in `dir`, through a temporary file so a crash never leaves half of one.
pub fn save(dir: &Path, state: &State) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let path = file_for(dir);
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, state.to_json())?;
    std::fs::rename(tmp, path)
}

/// Decides when to write: the state must have stopped changing for [`SETTLE`], and must differ from what is on disk.
#[derive(Debug, Default)]
pub struct Saver {
    last_written: Option<State>,
    pending: Option<(State, Duration)>,
}

impl Saver {
    pub fn new(on_disk: State) -> Self {
        Self {
            last_written: Some(on_disk),
            pending: None,
        }
    }

    /// Something is waiting for its settle time: the caller should ask for another frame.
    pub fn is_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Tell it the current state and the time since the last call. `Some(state)` when it is time to write it.
    pub fn tick(&mut self, now: State, dt: Duration) -> Option<State> {
        if self.last_written == Some(now) {
            self.pending = None;
            return None;
        }
        let waited = match self.pending {
            Some((p, w)) if p == now => w + dt,
            _ => Duration::ZERO,
        };
        if waited >= SETTLE {
            self.pending = None;
            self.last_written = Some(now);
            return Some(now);
        }
        self.pending = Some((now, waited));
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("bevy-ui-window-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    const SCREEN: Monitor = Monitor {
        x: 0,
        y: 0,
        w: 1920.0,
        h: 1080.0,
    };

    #[test]
    fn the_file_round_trips() {
        let s = State {
            width: 900.0,
            height: 600.0,
            position: Some((40, 60)),
            maximised: true,
        };
        assert_eq!(State::from_json(&s.to_json()), Ok(s));
        let d = State::default();
        assert_eq!(State::from_json(&d.to_json()), Ok(d));
    }

    #[test]
    fn a_bad_value_takes_its_default_and_a_size_is_held_to_its_range() {
        let s =
            State::from_json(r#"{"version":1,"width":"wide","height":10,"x":1.5,"y":2}"#).unwrap();
        assert_eq!(s.width, DEFAULT_SIZE.0);
        assert_eq!(s.height, MIN_SIZE.1);
        assert_eq!(s.position, None, "half a position is none");
        assert!(State::from_json("{}").is_err(), "no version");
        assert!(
            State::from_json(r#"{"version":99}"#).is_err(),
            "a newer file"
        );
        assert!(State::from_json("[1]").is_err());
    }

    #[test]
    fn a_position_off_every_monitor_is_dropped() {
        let on = State {
            position: Some((100, 100)),
            ..State::default()
        };
        assert_eq!(on.fit(&[SCREEN], 1.0).position, Some((100, 100)));
        let gone = State {
            position: Some((2500, 100)),
            ..State::default()
        };
        assert_eq!(
            gone.fit(&[SCREEN], 1.0).position,
            None,
            "the second monitor was unplugged"
        );
        let second = Monitor { x: 1920, ..SCREEN };
        assert_eq!(gone.fit(&[SCREEN, second], 1.0).position, Some((2500, 100)));
        // 1100 wide at x = 1000 on a 1920 monitor: 920 px (84 percent) is still on screen.
        let mostly_on = State {
            position: Some((1000, 100)),
            ..State::default()
        };
        assert_eq!(
            mostly_on.fit(&[SCREEN], 1.0).position,
            Some((1000, 100)),
            "most of it is still on screen"
        );
        // At x = 1500 only 420 px (38 percent) is.
        let hanging = State {
            position: Some((1500, 100)),
            ..State::default()
        };
        assert_eq!(hanging.fit(&[SCREEN], 1.0).position, None);
        let mostly_off = State {
            position: Some((1800, 100)),
            ..State::default()
        };
        assert_eq!(mostly_off.fit(&[SCREEN], 1.0).position, None);
        assert_eq!(
            gone.fit(&[], 1.0).position,
            Some((2500, 100)),
            "no list: plausible numbers stay"
        );
        let absurd = State {
            position: Some((900_000, 0)),
            ..State::default()
        };
        assert_eq!(absurd.fit(&[], 1.0).position, None);
        // On a 2x display the same logical window is twice as many physical pixels: 1100 x 720 logical is 2200 x 1440 physical, so
        // at (1000, 0) on a 1920 wide monitor most of it hangs off the edge.
        let hidpi = State {
            position: Some((1000, 0)),
            ..State::default()
        };
        assert_eq!(hidpi.fit(&[SCREEN], 1.0).position, Some((1000, 0)));
        assert_eq!(hidpi.fit(&[SCREEN], 2.0).position, None);
    }

    #[test]
    fn a_damaged_file_is_the_default_and_leaves_a_bad_copy() {
        let d = temp("bad");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(file_for(&d), "{ not json").unwrap();
        assert_eq!(load(&d), State::default());
        assert!(d.join("window.json.bad").exists());
        assert!(!file_for(&d).exists());
        assert_eq!(
            load(&temp("none")),
            State::default(),
            "no file is the default"
        );
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn save_then_load() {
        let d = temp("save");
        let s = State {
            width: 800.0,
            height: 500.0,
            position: Some((5, 6)),
            maximised: false,
        };
        save(&d, &s).unwrap();
        assert_eq!(load(&d), s);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn the_saver_waits_for_the_window_to_settle_and_writes_once() {
        let on_disk = State::default();
        let mut saver = Saver::new(on_disk);
        let moved = State {
            width: 1000.0,
            ..on_disk
        };
        let step = Duration::from_millis(200);
        assert_eq!(saver.tick(on_disk, step), None, "nothing changed");
        assert_eq!(saver.tick(moved, step), None, "just changed");
        assert_eq!(saver.tick(moved, step), None);
        let still = State {
            width: 1001.0,
            ..on_disk
        };
        assert_eq!(
            saver.tick(still, step),
            None,
            "still being dragged: the wait starts over"
        );
        assert_eq!(saver.tick(still, step), None);
        assert_eq!(saver.tick(still, step), None);
        assert_eq!(saver.tick(still, step), Some(still), "settled for 600 ms");
        assert_eq!(saver.tick(still, step), None, "written once");
        assert_eq!(
            saver.tick(on_disk, step),
            None,
            "going back to the old state starts a new wait"
        );
    }
}
