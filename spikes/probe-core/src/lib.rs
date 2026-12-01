//! Shared data core for the gitMedussa UI toolkit probes.
//!
//! Both probes (GPUI and Slint) load the same [`snapshot::Snapshot`] file and draw rows obtained
//! through the same pull-based row API, so the comparison measures the toolkits and not the data
//! path. See `README.md` for the full description.
//!
//! # Using it from a probe
//!
//! ```
//! use probe_core::history::{CommitRecord, ObjectId};
//! use probe_core::layout::EdgeKind;
//! use probe_core::rows::{RowOptions, Rows, LANE_PALETTE};
//! use probe_core::snapshot::Snapshot;
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! // A probe loads the fixture once:
//! //     let snap = Snapshot::load("probe-100k-topo.snap")?;
//! // Here a two-commit history is built in memory instead.
//! # let id = |n: u8| ObjectId::from_bytes(&[n; 20]).unwrap();
//! # let commit = |n: u8, parents: Vec<ObjectId>, subject: &str| CommitRecord {
//! #     id: id(n), parents, author_name: "Ada Okafor".into(), author_email: "ada@example.com".into(),
//! #     author_time: 1_700_000_000 - n as i64 * 3600, author_tz_minutes: 60,
//! #     subject: subject.into(), refs: vec![] };
//! let snap = Snapshot::from_records([commit(1, vec![id(2)], "Second"), commit(2, vec![], "First")]);
//!
//! // Once: size the list and the graph column.
//! let total_rows = snap.row_count();
//! let graph_lanes = snap.lane_width();
//! assert_eq!((total_rows, graph_lanes), (2, 1));
//!
//! // Every frame: fill the visible window into a reused buffer and draw it.
//! let mut rows = Rows::new(&snap);
//! let first_visible = 0;
//! rows.fill(first_visible..first_visible + 60, &RowOptions::default()); // clamped to 2 rows
//! for row in rows.iter() {
//!     let colour = LANE_PALETTE[row.node_color as usize];
//!     for edge in row.edges {
//!         match edge.kind {
//!             EdgeKind::Vertical | EdgeKind::TopToNode | EdgeKind::NodeToBottom => { /* straight */ }
//!             EdgeKind::CurveIn | EdgeKind::CurveOut => { /* elbow toward row.node_lane */ }
//!         }
//!     }
//!     let _ = (colour, row.short_sha, row.subject, row.author_initials, row.date, row.refs);
//! }
//! assert_eq!(rows.get(0).subject, "Second");
//! assert_eq!(rows.get(1).date, "1 hour ago");
//!
//! // Jump to a commit.
//! assert_eq!(snap.find_by_sha_prefix("0202"), Some(1));
//! # Ok(())
//! # }
//! ```

pub mod date;
pub mod diff;
pub mod generate;
pub mod history;
pub mod layout;
pub mod loader;
pub mod rng;
pub mod rows;
pub mod snapshot;
