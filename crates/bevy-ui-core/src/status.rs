//! One status vocabulary for every list, table and chip. Pure: no drawing, no IO.
//!
//! Sources use different words for the same few facts ("Succeeded", "done", "healthy", "stale", "released"). [`Status::from_word`] reads any of them and
//! gives one [`Status`], which has one plain English [`Status::label`], one [`Severity`], one sort rank, one glyph hint (so
//! colour is never the only cue) and one colour role named after the four state tokens every skin already defines
//! (`done`, `working`, `blocked`, `idle`).
//!

/// One status of a row on any Orgs page.
///
/// The first seven are the common job states. The rest cover facts those seven cannot say without lying: something that waits on
/// a person, something idle, and the health of a host or an account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    Queued,
    Running,
    Waiting,
    Succeeded,
    Failed,
    Cancelled,
    Blocked,
    /// An item or request that waits on a person (`needs-you`).
    NeedsYou,
    Idle,
    /// A host, device or connection that answers (`healthy`, `online`, `connected`).
    Healthy,
    /// An account, member or switch that is on (`active`, `enabled`).
    Active,
    /// Answers badly or not recently (`degraded`, `stale`, `unhealthy`).
    Degraded,
    Offline,
    /// A word this build does not know. Shown as "Unknown", never dropped, never guessed.
    Unknown,
}

/// How loud a status is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Neutral,
    Info,
    Success,
    Warning,
    Danger,
}

/// The shape that goes with a status, so a chip reads without its colour. The window draws it; this unit only names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StatusGlyph {
    Dot,
    Check,
    Cross,
    Clock,
    Pause,
    Alert,
    Spinner,
}

/// The state token a status is drawn in: the names of `Tokens::done`, `working`, `blocked` and `idle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColorRole {
    Done,
    Working,
    Blocked,
    Idle,
}

impl ColorRole {
    /// The token's field name in `Tokens` and in a theme file (`colors.<name>`).
    pub const fn token_name(self) -> &'static str {
        match self {
            ColorRole::Done => "done",
            ColorRole::Working => "working",
            ColorRole::Blocked => "blocked",
            ColorRole::Idle => "idle",
        }
    }
}

/// Every status, in rank order.
pub const ALL: [Status; 14] = [
    Status::NeedsYou,
    Status::Failed,
    Status::Blocked,
    Status::Offline,
    Status::Degraded,
    Status::Waiting,
    Status::Running,
    Status::Queued,
    Status::Idle,
    Status::Active,
    Status::Healthy,
    Status::Succeeded,
    Status::Cancelled,
    Status::Unknown,
];

/// The statuses a "Status" filter offers for a page of jobs, in the order of the lane chips (spec D3).
pub const JOB_LANES: [Status; 5] = [
    Status::Queued,
    Status::Running,
    Status::Succeeded,
    Status::Failed,
    Status::Cancelled,
];

impl Status {
    /// The words a chip shows. Plain English, always present.
    pub const fn label(self) -> &'static str {
        match self {
            Status::Queued => "Queued",
            Status::Running => "Running",
            Status::Waiting => "Waiting",
            Status::Succeeded => "Succeeded",
            Status::Failed => "Failed",
            Status::Cancelled => "Cancelled",
            Status::Blocked => "Blocked",
            Status::NeedsYou => "Needs you",
            Status::Idle => "Idle",
            Status::Healthy => "Healthy",
            Status::Active => "Active",
            Status::Degraded => "Degraded",
            Status::Offline => "Offline",
            Status::Unknown => "Unknown",
        }
    }

    /// A stable lower case id for filters, saved views and the rig dump (`needs-you`).
    pub const fn id(self) -> &'static str {
        match self {
            Status::Queued => "queued",
            Status::Running => "running",
            Status::Waiting => "waiting",
            Status::Succeeded => "succeeded",
            Status::Failed => "failed",
            Status::Cancelled => "cancelled",
            Status::Blocked => "blocked",
            Status::NeedsYou => "needs-you",
            Status::Idle => "idle",
            Status::Healthy => "healthy",
            Status::Active => "active",
            Status::Degraded => "degraded",
            Status::Offline => "offline",
            Status::Unknown => "unknown",
        }
    }

    /// Read an id written by [`Status::id`] (a saved view). Anything else is `None`; use [`Status::from_word`] for free-form words.
    pub fn from_id(s: &str) -> Option<Status> {
        ALL.into_iter().find(|x| x.id() == s)
    }

    pub const fn severity(self) -> Severity {
        match self {
            Status::Queued | Status::Idle | Status::Cancelled | Status::Unknown => {
                Severity::Neutral
            }
            Status::Running => Severity::Info,
            Status::Succeeded | Status::Healthy | Status::Active => Severity::Success,
            Status::Waiting | Status::Blocked | Status::NeedsYou | Status::Degraded => {
                Severity::Warning
            }
            Status::Failed | Status::Offline => Severity::Danger,
        }
    }

    /// Sort rank, lowest first: what needs a person, then what is wrong, then what moves, then what is calm. Unique per status.
    pub const fn rank(self) -> u8 {
        match self {
            Status::NeedsYou => 0,
            Status::Failed => 1,
            Status::Blocked => 2,
            Status::Offline => 3,
            Status::Degraded => 4,
            Status::Waiting => 5,
            Status::Running => 6,
            Status::Queued => 7,
            Status::Idle => 8,
            Status::Active => 9,
            Status::Healthy => 10,
            Status::Succeeded => 11,
            Status::Cancelled => 12,
            Status::Unknown => 13,
        }
    }

    pub const fn glyph_hint(self) -> StatusGlyph {
        match self {
            Status::Queued => StatusGlyph::Clock,
            Status::Running => StatusGlyph::Spinner,
            Status::Waiting => StatusGlyph::Pause,
            Status::Succeeded | Status::Healthy => StatusGlyph::Check,
            Status::Failed | Status::Offline => StatusGlyph::Cross,
            Status::Blocked | Status::NeedsYou | Status::Degraded => StatusGlyph::Alert,
            Status::Cancelled | Status::Idle | Status::Active | Status::Unknown => StatusGlyph::Dot,
        }
    }

    /// The state token this status is drawn in. The skins define four state tokens, so several statuses share one; the glyph and
    /// the label tell them apart. `done` is the success green, `working` the amber of anything in motion or waiting, `blocked`
    /// the red of anything that needs a person or went wrong, `idle` the dim grey.
    pub const fn color_role(self) -> ColorRole {
        match self {
            Status::Succeeded | Status::Healthy | Status::Active => ColorRole::Done,
            Status::Running | Status::Waiting | Status::Blocked | Status::Degraded => {
                ColorRole::Working
            }
            Status::Failed | Status::Offline | Status::NeedsYou => ColorRole::Blocked,
            Status::Queued | Status::Idle | Status::Cancelled | Status::Unknown => ColorRole::Idle,
        }
    }

    /// The job has ended and will not change by itself.
    pub const fn is_terminal(self) -> bool {
        matches!(self, Status::Succeeded | Status::Failed | Status::Cancelled)
    }

    /// A person has to do something.
    pub const fn needs_attention(self) -> bool {
        matches!(
            self,
            Status::NeedsYou | Status::Failed | Status::Blocked | Status::Offline
        )
    }

    /// Read any status word a backend might send. Case, spaces, `_` and `-` do not matter
    /// (`Needs you`, `needs_you`, `needs-you`). `waiting-timer`, `waiting-signal` and any `waiting*` word are Waiting.
    ///
    /// A word that is not known gives `Unknown`, so a newer backend never hides a row.
    pub fn from_word(raw: &str) -> Status {
        let n = normalise(raw);
        match n.as_str() {
            // queued work
            "queued"
            | "pending"
            | "scheduled"
            | "retrying"
            | "backlog"
            | "ready"
            | "draft"
            | "invited"
            | "submitted"
            | "awaiting-acceptance"
            | "trial"
            | "trialing" => Status::Queued,
            // in motion
            "running" | "working" | "started" | "in-progress" => Status::Running,
            // held up, but not wrong
            "waiting" | "held" | "paused" | "review" | "incomplete" => Status::Waiting,
            s if s.starts_with("waiting") => Status::Waiting,
            // finished well
            "succeeded" | "success" | "done" | "completed" | "complete" | "approved"
            | "released" | "accepted" | "merged" | "ok" | "passing" => Status::Succeeded,
            // finished badly
            "failed" | "failing" | "error" | "dead" | "timed-out" => Status::Failed,
            // stopped on purpose or by time
            "cancelled" | "canceled" | "expired" | "withdrawn" | "revoked" | "removed"
            | "deprovisioned" | "denied" | "rejected" | "exited" | "archived" => Status::Cancelled,
            // held by a rule or a bill
            "blocked" | "flagged" | "suspended" | "closed" | "past-due" => Status::Blocked,
            "needs-you" => Status::NeedsYou,
            "idle" | "away" | "disabled" => Status::Idle,
            "healthy" | "online" | "connected" => Status::Healthy,
            "active" | "enabled" | "role-assigned" => Status::Active,
            "degraded" | "stale" | "unhealthy" => Status::Degraded,
            "offline" | "detached" | "disconnected" => Status::Offline,
            _ => Status::Unknown,
        }
    }
}

/// Lower case, trimmed, with spaces and underscores as hyphens.
fn normalise(raw: &str) -> String {
    raw.trim()
        .chars()
        .map(|c| match c {
            ' ' | '_' => '-',
            c => c.to_ascii_lowercase(),
        })
        .collect()
}

/// The four states of a long-running worker, task or session, each with a state token (`blocked`, `done`, `working`, `idle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Activity {
    /// Waiting on a human decision.
    Blocked,
    /// A result is ready.
    Done,
    Working,
    Idle,
}

impl Activity {
    /// Attention order: lower sorts first.
    pub fn rank(self) -> u8 {
        match self {
            Activity::Blocked => 0,
            Activity::Done => 1,
            Activity::Working => 2,
            Activity::Idle => 3,
        }
    }
    /// The lower-case name, as a wire format would carry it.
    pub fn as_str(self) -> &'static str {
        match self {
            Activity::Blocked => "blocked",
            Activity::Done => "done",
            Activity::Working => "working",
            Activity::Idle => "idle",
        }
    }
    /// The words a row shows for the state.
    pub fn label(self) -> &'static str {
        match self {
            Activity::Blocked => "Needs you",
            Activity::Done => "Done",
            Activity::Working => "Working",
            Activity::Idle => "Idle",
        }
    }
    /// Blocked and done need a person.
    pub fn needs_you(self) -> bool {
        matches!(self, Activity::Blocked | Activity::Done)
    }
    /// Read a name written by [`Activity::as_str`].
    pub fn parse(s: &str) -> Option<Activity> {
        match s {
            "blocked" => Some(Activity::Blocked),
            "done" => Some(Activity::Done),
            "working" => Some(Activity::Working),
            "idle" => Some(Activity::Idle),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_are_unique_and_ordered_like_all() {
        let ranks: Vec<u8> = ALL.iter().map(|s| s.rank()).collect();
        let mut sorted = ranks.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), ALL.len());
        assert_eq!(ranks, sorted, "ALL is listed in rank order");
    }

    #[test]
    fn ids_round_trip() {
        for s in ALL {
            assert_eq!(Status::from_id(s.id()), Some(s));
        }
    }

    #[test]
    fn words_normalise() {
        assert_eq!(Status::from_word("Needs you"), Status::NeedsYou);
        assert_eq!(Status::from_word("in_progress"), Status::Running);
        assert_eq!(Status::from_word("waiting-timer"), Status::Waiting);
        assert_eq!(Status::from_word("???"), Status::Unknown);
    }

    #[test]
    fn activity_round_trips() {
        for a in [
            Activity::Blocked,
            Activity::Done,
            Activity::Working,
            Activity::Idle,
        ] {
            assert_eq!(Activity::parse(a.as_str()), Some(a));
        }
    }
}
