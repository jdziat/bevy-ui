//! Native file and folder dialogs, without blocking a frame.
//!
//! macOS and Windows show their own panels; Linux asks the desktop portal over D-Bus (no GTK needed). A dialog runs on its own
//! thread and the app polls the answer each frame:
//!
//! ```ignore
//! // on a click
//! pending.0 = Some(Dialog::open_file("Open a note").filter("Text", &["txt", "md"]).spawn());
//! // every frame
//! if let Some(p) = pending.0.as_ref().and_then(Pending::poll) {
//!     pending.0 = None;
//!     match p { Outcome::Picked(path) => open(path), Outcome::Cancelled => {}, Outcome::Failed(why) => show(why) }
//! }
//! ```
//!
//! Failing to show a dialog never panics and never hangs: no session bus, or no portal service, is `Outcome::Failed(reason)`.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

/// A portal that is missing answers in a few milliseconds. A person cannot open a picker and cancel it that fast, so a `None` sooner
/// than this is read as "the portal failed", not "cancelled".
pub const FAST_NONE: Duration = Duration::from_millis(300);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Folder,
    OpenFile,
    OpenFiles,
    SaveFile,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Picked(PathBuf),
    /// `OpenFiles` only.
    PickedMany(Vec<PathBuf>),
    /// The person closed the dialog.
    Cancelled,
    /// No dialog could be shown. The text is for a status line.
    Failed(String),
}

/// A dialog to show.
#[derive(Debug, Clone)]
pub struct Dialog {
    pub kind: Kind,
    pub title: String,
    pub start_dir: Option<PathBuf>,
    /// For a save dialog: the name the field starts with.
    pub file_name: Option<String>,
    /// `(label, extensions without the dot)`.
    pub filters: Vec<(String, Vec<String>)>,
}

impl Dialog {
    fn new(kind: Kind, title: &str) -> Self {
        Self {
            kind,
            title: title.to_string(),
            start_dir: None,
            file_name: None,
            filters: Vec::new(),
        }
    }
    pub fn open_file(title: &str) -> Self {
        Self::new(Kind::OpenFile, title)
    }
    pub fn open_files(title: &str) -> Self {
        Self::new(Kind::OpenFiles, title)
    }
    pub fn save_file(title: &str) -> Self {
        Self::new(Kind::SaveFile, title)
    }
    pub fn folder(title: &str) -> Self {
        Self::new(Kind::Folder, title)
    }
    pub fn start_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.start_dir = Some(dir.into());
        self
    }
    pub fn file_name(mut self, name: &str) -> Self {
        self.file_name = Some(name.to_string());
        self
    }
    pub fn filter(mut self, label: &str, extensions: &[&str]) -> Self {
        self.filters.push((
            label.to_string(),
            extensions
                .iter()
                .map(|e| e.trim_start_matches('.').to_string())
                .collect(),
        ));
        self
    }

    /// Show it on a new thread and return at once.
    pub fn spawn(self) -> Pending {
        let (tx, rx) = channel();
        let spawned = std::thread::Builder::new()
            .name("bevy-ui-dialog".into())
            .spawn(move || {
                let _ = tx.send(self.run_blocking());
            });
        match spawned {
            Ok(_) => Pending { rx: Mutex::new(rx) },
            Err(e) => {
                let (tx, rx) = channel();
                let _ = tx.send(Outcome::Failed(format!("could not start the dialog: {e}")));
                Pending { rx: Mutex::new(rx) }
            }
        }
    }

    /// Show it and wait. Do not call this on the frame loop; use [`Dialog::spawn`].
    pub fn run_blocking(&self) -> Outcome {
        if let Err(e) = session_ready() {
            return Outcome::Failed(e);
        }
        let rt = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => rt,
            Err(e) => return Outcome::Failed(format!("could not start the dialog runtime: {e}")),
        };
        let mut d = rfd::AsyncFileDialog::new().set_title(&self.title);
        if let Some(dir) = &self.start_dir {
            d = d.set_directory(dir);
        }
        if let Some(name) = &self.file_name {
            d = d.set_file_name(name);
        }
        for (label, exts) in &self.filters {
            let exts: Vec<&str> = exts.iter().map(String::as_str).collect();
            d = d.add_filter(label, &exts);
        }
        let started = Instant::now();
        let kind = self.kind;
        rt.block_on(async move {
            match kind {
                Kind::Folder => one(
                    d.pick_folder().await.map(|h| h.path().to_path_buf()),
                    started,
                ),
                Kind::OpenFile => one(d.pick_file().await.map(|h| h.path().to_path_buf()), started),
                Kind::SaveFile => one(d.save_file().await.map(|h| h.path().to_path_buf()), started),
                Kind::OpenFiles => match d.pick_files().await {
                    Some(v) if !v.is_empty() => {
                        Outcome::PickedMany(v.iter().map(|h| h.path().to_path_buf()).collect())
                    }
                    _ => none(started),
                },
            }
        })
    }
}

fn one(p: Option<PathBuf>, started: Instant) -> Outcome {
    p.map_or_else(|| none(started), Outcome::Picked)
}

fn none(started: Instant) -> Outcome {
    interpret_none(started.elapsed())
}

/// `rfd` answers `None` for both "cancelled" and "the portal failed". The time it took tells them apart.
pub fn interpret_none(elapsed: Duration) -> Outcome {
    if elapsed < FAST_NONE && cfg!(all(unix, not(target_os = "macos"))) {
        Outcome::Failed(
            "no file chooser answered (is xdg-desktop-portal running on the session bus?)".into(),
        )
    } else {
        Outcome::Cancelled
    }
}

/// Is there anything to show a dialog with? Only Linux can lack it: the portal lives on the session bus.
pub fn session_ready() -> Result<(), String> {
    if !cfg!(all(unix, not(target_os = "macos"))) {
        return Ok(());
    }
    session_bus(
        std::env::var_os("DBUS_SESSION_BUS_ADDRESS"),
        std::env::var_os("XDG_RUNTIME_DIR"),
    )
}

/// `session_ready`'s rule on Linux, with the environment injected.
pub fn session_bus(
    address: Option<std::ffi::OsString>,
    runtime_dir: Option<std::ffi::OsString>,
) -> Result<(), String> {
    let Some(addr) = address.filter(|a| !a.is_empty()) else {
        // `dbus-user-session` systems have the bus at a fixed path without setting the variable.
        return match runtime_dir.map(|d| PathBuf::from(d).join("bus")) {
            Some(p) if p.exists() => Ok(()),
            _ => Err("no D-Bus session bus (DBUS_SESSION_BUS_ADDRESS is not set)".into()),
        };
    };
    let addr = addr.to_string_lossy().into_owned();
    if let Some(path) = addr
        .split(',')
        .next()
        .and_then(|f| f.strip_prefix("unix:path="))
        && !PathBuf::from(path).exists()
    {
        return Err(format!(
            "the D-Bus session bus socket {path} does not exist"
        ));
    }
    Ok(())
}

/// A dialog that is open. Poll it every frame. It is `Send` and `Sync`, so it can sit in a Bevy resource.
#[derive(Debug)]
pub struct Pending {
    rx: Mutex<Receiver<Outcome>>,
}

impl Pending {
    /// The answer, once there is one. Takes it: later polls give `None`.
    pub fn poll(&self) -> Option<Outcome> {
        let rx = self.rx.lock().unwrap_or_else(|e| e.into_inner());
        match rx.try_recv() {
            Ok(o) => Some(o),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Outcome::Failed(
                "the dialog thread ended without an answer".into(),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fast_none_is_a_failure_on_linux_and_a_cancel_elsewhere() {
        let fast = interpret_none(Duration::from_millis(5));
        if cfg!(all(unix, not(target_os = "macos"))) {
            assert!(matches!(fast, Outcome::Failed(_)));
        } else {
            assert_eq!(fast, Outcome::Cancelled);
        }
        assert_eq!(interpret_none(Duration::from_secs(4)), Outcome::Cancelled);
    }

    #[test]
    fn the_session_bus_rule() {
        let s = |v: &str| Some(std::ffi::OsString::from(v));
        assert!(session_bus(None, None).is_err());
        assert!(session_bus(s(""), None).is_err());
        assert!(session_bus(s("unix:path=/definitely/not/here"), None).is_err());
        assert!(
            session_bus(s("unix:abstract=/tmp/dbus-x"), None).is_ok(),
            "abstract sockets are left to the portal call"
        );
        let d = std::env::temp_dir().join(format!("bevy-ui-bus-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert!(
            session_bus(None, Some(d.clone().into())).is_err(),
            "no bus file there"
        );
        std::fs::write(d.join("bus"), "").unwrap();
        assert!(session_bus(None, Some(d.clone().into())).is_ok());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_pending_dialog_can_live_in_a_bevy_resource() {
        fn assert_resource<T: Send + Sync + 'static>() {}
        assert_resource::<Pending>();
    }

    #[test]
    fn builder_collects_filters_without_the_dot() {
        let d = Dialog::save_file("Save")
            .file_name("a.md")
            .filter("Markdown", &[".md", "txt"])
            .start_dir("/tmp");
        assert_eq!(
            d.filters,
            vec![(
                "Markdown".to_string(),
                vec!["md".to_string(), "txt".to_string()]
            )]
        );
        assert_eq!(d.file_name.as_deref(), Some("a.md"));
        assert_eq!(d.kind, Kind::SaveFile);
    }

    #[test]
    fn with_no_session_a_spawned_dialog_answers_failed_and_does_not_hang() {
        if !cfg!(all(unix, not(target_os = "macos"))) || session_ready().is_ok() {
            return; // this machine can show a dialog; the test would open a real one
        }
        let p = Dialog::open_file("Open").spawn();
        let start = Instant::now();
        let got = loop {
            if let Some(o) = p.poll() {
                break o;
            }
            assert!(start.elapsed() < Duration::from_secs(5), "the dialog hung");
            std::thread::sleep(Duration::from_millis(10));
        };
        assert!(matches!(got, Outcome::Failed(_)));
    }
}
