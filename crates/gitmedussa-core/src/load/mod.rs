//! The commit loader: runs `git log` on a background thread and sends compact batches.

mod fields;
mod record;
mod refs;

pub(crate) use record::RawCommit;
