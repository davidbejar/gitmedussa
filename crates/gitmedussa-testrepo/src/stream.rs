//! Writer for the `git fast-import` stream format (see `git help fast-import`).

use std::io::{self, Write};

use crate::data::Person;
use crate::longfile::Change;

/// One commit to write.
pub struct CommitSpec<'a> {
    pub author: &'a Person,
    pub author_time: i64,
    pub committer: &'a Person,
    pub committer_time: i64,
    pub message: &'a str,
    /// Marks of the parents; the first one also supplies the tree.
    pub parents: &'a [u32],
    /// A small file to change, as (path, contents). Merges leave it out.
    pub change: Option<(&'a str, &'a str)>,
    /// The long file of the blame benchmark, when this commit changes it.
    pub long_file: Option<&'a Change>,
}

pub struct StreamWriter<W: Write> {
    sink: W,
    line: String,
    last_mark: u32,
}

fn zone(minutes: i32) -> String {
    let sign = if minutes < 0 { '-' } else { '+' };
    let m = minutes.abs();
    format!("{sign}{:02}{:02}", m / 60, m % 60)
}

impl<W: Write> StreamWriter<W> {
    pub fn new(sink: W) -> Self {
        StreamWriter {
            sink,
            line: String::with_capacity(512),
            last_mark: 0,
        }
    }

    /// Commits written so far (marks run from 1 to this number).
    pub fn count(&self) -> u32 {
        self.last_mark
    }

    /// Writes a commit onto `branch` and returns its mark.
    pub fn commit(&mut self, branch: &str, c: &CommitSpec) -> io::Result<u32> {
        use std::fmt::Write as _;
        self.last_mark += 1;
        let mark = self.last_mark;
        let text = format!("{}\n", c.message);
        let b = &mut self.line;
        b.clear();
        let _ = write!(
            b,
            "commit {branch}\nmark :{mark}\nauthor {} <{}> {} {}\ncommitter {} <{}> {} {}\ndata {}\n{text}",
            c.author.name,
            c.author.email,
            c.author_time,
            zone(c.author.offset),
            c.committer.name,
            c.committer.email,
            c.committer_time,
            zone(c.committer.offset),
            text.len(),
        );
        for (i, parent) in c.parents.iter().enumerate() {
            let keyword = if i == 0 { "from" } else { "merge" };
            let _ = writeln!(b, "{keyword} :{parent}");
        }
        if let Some((path, body)) = c.change {
            let _ = write!(b, "M 100644 inline {path}\ndata {}\n{body}\n", body.len());
        }
        if let Some(long) = c.long_file {
            if let Some(old) = &long.delete {
                let _ = writeln!(b, "D {old}");
            }
            let _ = write!(
                b,
                "M 100644 inline {}\ndata {}\n{}\n",
                long.path,
                long.body.len(),
                long.body
            );
        }
        b.push('\n');
        self.sink.write_all(self.line.as_bytes())?;
        Ok(mark)
    }

    /// Makes `refname` point at the commit with `mark`.
    pub fn point(&mut self, refname: &str, mark: u32) -> io::Result<()> {
        write!(self.sink, "reset {refname}\nfrom :{mark}\n\n")
    }

    pub fn annotated_tag(
        &mut self,
        name: &str,
        mark: u32,
        tagger: &Person,
        when: i64,
        message: &str,
    ) -> io::Result<()> {
        let text = format!("{message}\n");
        write!(
            self.sink,
            "tag {name}\nfrom :{mark}\ntagger {} <{}> {when} {}\ndata {}\n{text}\n",
            tagger.name,
            tagger.email,
            zone(tagger.offset),
            text.len()
        )
    }

    /// Ends the stream and gives the sink back.
    pub fn finish(mut self) -> io::Result<W> {
        self.sink.write_all(b"done\n")?;
        Ok(self.sink)
    }
}
