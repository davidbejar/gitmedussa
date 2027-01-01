//! A parsed commit object: what the details panel needs beyond the commit store.
//!
//! The store keeps the author and the subject of every commit and nothing else. The panel also
//! shows the whole message (subject and body) and who committed, which only the object itself has.
//! [`CommitObject::parse`] reads the bytes `git cat-file` gives for a commit.
//!
//! # What is tolerated
//!
//! The parser never fails and never panics: whatever is wrong is left out or flagged.
//!
//! - **Headers** end at the first empty line. A header line that starts with a space continues
//!   the one before it (`gpgsig`, `mergetag`): it is skipped, and signatures are never verified.
//! - **Encoding.** A message is UTF-8 unless an `encoding` header says otherwise. `ISO-8859-1`
//!   and its common spellings are decoded (every byte is the character of the same number). Any
//!   other encoding is shown as lossy UTF-8 and recorded in [`CommitObject::encoding`], so the
//!   panel can say so. Invalid UTF-8 is replaced with U+FFFD and sets [`CommitObject::lossy`].
//! - **Line ends.** `\r\n` in the message reads as `\n`.
//! - **Missing parts.** No blank line, or nothing after it: an empty message. A message of one
//!   paragraph: an empty body.
//! - **Size.** Only the first [`MAX_MESSAGE_BYTES`] bytes of the message are kept, cut on a
//!   character boundary; [`CommitObject::truncated`] says so. The caller reads at most
//!   [`MAX_COMMIT_READ`] bytes of the object, so a commit object of 100 MB is never in memory.

use std::borrow::Cow;
use std::collections::HashSet;

use crate::oid::ObjectId;

/// The most bytes of a commit object that are read: the headers (parents, signatures) and the
/// start of the message. A larger object is read up to here and the message is flagged as
/// truncated.
pub const MAX_COMMIT_READ: u64 = 256 * 1024;

/// The most bytes of the message that are kept for display.
pub const MAX_MESSAGE_BYTES: usize = 64 * 1024;

/// Who did something and when: a Git author or committer line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Signature {
    /// The name, decoded as the message is.
    pub name: String,
    /// The email address, without the angle brackets.
    pub email: String,
    /// Seconds since 1970-01-01 00:00:00 UTC; 0 when the line has no readable time.
    pub time: i64,
    /// The UTC offset in minutes, east positive (`+0530` is 330); 0 when unreadable.
    pub utc_offset_minutes: i16,
}

/// The encoding a commit says its message is in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum MessageEncoding {
    /// UTF-8: no `encoding` header, or one that says so.
    #[default]
    Utf8,
    /// ISO-8859-1 (Latin-1): decoded exactly.
    Latin1,
    /// Another encoding, named as the commit names it: the text is shown as lossy UTF-8.
    Other(String),
}

/// A commit as its object stores it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommitObject {
    /// The tree the commit records.
    pub tree: Option<ObjectId>,
    /// The parents, first parent first.
    pub parents: Vec<ObjectId>,
    /// The author line.
    pub author: Option<Signature>,
    /// The committer line.
    pub committer: Option<Signature>,
    /// The encoding the commit declares.
    pub encoding: MessageEncoding,
    /// The first paragraph of the message on one line (what `git log --format=%s` prints).
    pub subject: String,
    /// The rest of the message, without leading blank lines and trailing whitespace.
    pub body: String,
    /// True when the message was cut: it is longer than [`MAX_MESSAGE_BYTES`] or the object was
    /// not read to its end.
    pub truncated: bool,
    /// True when bytes could not be decoded and were replaced (invalid UTF-8, or a message in an
    /// encoding that is not decoded).
    pub lossy: bool,
}

/// Someone a `Co-authored-by: Name <email>` trailer names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoAuthor {
    /// The name: the value before its `<`, trimmed. When the trailer gives only `<email>`, the
    /// email, so that a name is always there to show.
    pub name: String,
    /// The address between `<` and `>`; `None` when the trailer gives none, or an empty one.
    pub email: Option<String>,
}

/// The co-authors of a commit, as its message's final trailer block names them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CoAuthors {
    /// The message was read whole: whoever its `Co-authored-by` trailers name (often nobody), in
    /// their order, each once.
    Known(Vec<CoAuthor>),
    /// The message was cut ([`CommitObject::truncated`]): its real final trailer block may be
    /// in the part that was not read, so nobody is named rather than a guess.
    MessageTruncated,
}

impl CommitObject {
    /// Parses the bytes of a commit object. `input_truncated` is true when `bytes` is only the
    /// start of the object (it was larger than [`MAX_COMMIT_READ`]).
    pub fn parse(bytes: &[u8], input_truncated: bool) -> CommitObject {
        let mut commit = CommitObject::default();
        let mut author: Option<&[u8]> = None;
        let mut committer: Option<&[u8]> = None;
        let mut encoding: Option<&[u8]> = None;
        let mut message: &[u8] = &[];

        let mut position = 0;
        while position < bytes.len() {
            let end = bytes[position..]
                .iter()
                .position(|&b| b == b'\n')
                .map_or(bytes.len(), |n| position + n);
            let next = (end + 1).min(bytes.len());
            let line = strip_cr(&bytes[position..end]);
            position = next;
            if line.is_empty() {
                message = &bytes[next..];
                break;
            }
            if line[0] == b' ' {
                // A continuation of the header before (a signature, a merge tag): skipped.
                continue;
            }
            let (key, value) = match line.iter().position(|&b| b == b' ') {
                Some(space) => (&line[..space], &line[space + 1..]),
                None => (line, &line[line.len()..]),
            };
            match key {
                b"tree" if commit.tree.is_none() => {
                    commit.tree = ObjectId::from_hex_bytes(value).ok();
                }
                b"parent" => {
                    if let Ok(parent) = ObjectId::from_hex_bytes(value) {
                        commit.parents.push(parent);
                    }
                }
                b"author" if author.is_none() => author = Some(value),
                b"committer" if committer.is_none() => committer = Some(value),
                b"encoding" if encoding.is_none() => encoding = Some(value),
                _ => {}
            }
        }

        commit.encoding = encoding.map_or(MessageEncoding::Utf8, message_encoding);
        let mut lossy = false;
        commit.author = author.map(|line| signature(&decode(line, &commit.encoding, &mut lossy)));
        commit.committer =
            committer.map(|line| signature(&decode(line, &commit.encoding, &mut lossy)));

        let mut cut = false;
        if message.len() > MAX_MESSAGE_BYTES {
            let mut end = MAX_MESSAGE_BYTES;
            if commit.encoding != MessageEncoding::Latin1 {
                // Do not cut a character in two.
                while end > 0 && message[end] & 0xc0 == 0x80 {
                    end -= 1;
                }
            }
            message = &message[..end];
            cut = true;
        }
        if (cut || input_truncated) && commit.encoding != MessageEncoding::Latin1 {
            message = without_partial_character(message);
        }
        commit.truncated = cut || input_truncated;

        let text = decode(message, &commit.encoding, &mut lossy);
        commit.lossy = lossy;
        let text = if text.contains('\r') {
            Cow::Owned(text.replace("\r\n", "\n"))
        } else {
            text
        };
        let (subject, body) = split_message(&text);
        commit.subject = subject;
        commit.body = body;
        commit
    }

    /// The people the message's `Co-authored-by` trailers name. See [`CoAuthors`].
    ///
    /// Only the final trailer block counts, found as Git finds it for `git log
    /// --format=%(trailers)` (`trailer.c`): the last paragraph of the body, after trailing comment
    /// lines and an old `Conflicts:` list are set aside, if all its lines are trailers, or if Git
    /// wrote one of them (`Signed-off-by: `, `(cherry picked from commit `) and at least a quarter
    /// are trailers. A line starting with a space, a tab or a carriage return continues the
    /// trailer before it; a comment line ends it. Blank means ASCII white space only, as for Git.
    /// A scissors line (`# ---…--- >8 ---…---`) and what follows it are set aside. The subject
    /// never holds trailers. The key is read without regard to case, with optional spaces before
    /// the colon. Not read: trailer keys and separators a repository configures (`trailer.*`,
    /// `core.commentChar`), and the `---` patch divider, which Git does not apply to commit
    /// messages either. Where this reading differs from Git's on purpose: `\r\n` is read as `\n`
    /// before anything else (so a `Conflicts:\r\n` list is set aside too), and the spaces at the
    /// end of a folded line become one space.
    ///
    /// A co-author named again (the same name, or the same email in any case) is kept once,
    /// where it first appears.
    pub fn co_authors(&self) -> CoAuthors {
        if self.truncated {
            return CoAuthors::MessageTruncated;
        }
        // The names and the emails (in lower case) named so far: a look-up each, so that a
        // message of thousands of trailers costs time in proportion to its length.
        let mut names: HashSet<String> = HashSet::new();
        let mut emails: HashSet<String> = HashSet::new();
        let mut people: Vec<CoAuthor> = Vec::new();
        for value in trailer_values(&self.body, CO_AUTHORED_BY) {
            let Some(person) = co_author(&value) else {
                continue;
            };
            let email = person.email.as_deref().map(str::to_ascii_lowercase);
            if names.contains(&person.name) || email.as_ref().is_some_and(|e| emails.contains(e)) {
                continue;
            }
            names.insert(person.name.clone());
            emails.extend(email);
            people.push(person);
        }
        CoAuthors::Known(people)
    }

    /// The bytes of heap memory this value holds, for a cache that is bounded by size.
    pub fn heap_bytes(&self) -> usize {
        let signature = |s: &Option<Signature>| {
            s.as_ref()
                .map_or(0, |s| s.name.capacity() + s.email.capacity())
        };
        self.parents.capacity() * std::mem::size_of::<ObjectId>()
            + self.subject.capacity()
            + self.body.capacity()
            + signature(&self.author)
            + signature(&self.committer)
            + match &self.encoding {
                MessageEncoding::Other(name) => name.capacity(),
                _ => 0,
            }
    }
}

/// The trailer key of a co-author.
const CO_AUTHORED_BY: &str = "Co-authored-by";

/// The starts of the lines Git itself writes into a trailer block (`git_generated_prefixes` in
/// Git's `trailer.c`).
const GIT_GENERATED_PREFIXES: [&str; 2] = ["Signed-off-by: ", "(cherry picked from commit "];

fn is_comment(line: &str) -> bool {
    line.starts_with('#')
}

/// Git's `isspace`, which knows only ASCII white space (a line has no `\n`).
fn is_git_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r')
}

/// A line that continues the trailer before it.
fn starts_with_space(line: &str) -> bool {
    line.bytes().next().is_some_and(is_git_space)
}

/// An empty line or one of white space only, as Git's `is_blank_line` sees it: a line of a
/// no-break space is not blank.
fn is_git_blank(line: &str) -> bool {
    line.bytes().all(is_git_space)
}

/// The line from which `git commit` cuts a message (Git's `cut_line`, after the comment
/// character): it and everything after it are no part of the message.
const SCISSORS: &str = "# ------------------------ >8 ------------------------";

/// Where the separator of a trailer line is: a token of letters, digits and `-`, optional spaces,
/// then `:` (Git's `find_separator`). `None` for any other line.
fn trailer_separator(line: &str) -> Option<usize> {
    let mut whitespace = false;
    for (at, byte) in line.bytes().enumerate() {
        if byte == b':' {
            return Some(at);
        }
        if !whitespace && (byte.is_ascii_alphanumeric() || byte == b'-') {
            continue;
        }
        if at != 0 && (byte == b' ' || byte == b'\t') {
            whitespace = true;
            continue;
        }
        break;
    }
    None
}

/// How many lines at the end of the body Git sets aside before it looks for trailers: trailing
/// comment and empty lines and an old `Conflicts:` list (Git's `ignored_log_message_bytes`).
fn ignored_tail(lines: &[&str]) -> usize {
    let mut start: Option<usize> = None;
    let mut in_conflicts = false;
    for (at, line) in lines.iter().enumerate() {
        if is_comment(line) || line.is_empty() {
            start.get_or_insert(at);
        } else if *line == "Conflicts:" {
            in_conflicts = true;
            start.get_or_insert(at);
        } else if in_conflicts && line.starts_with('\t') {
            // A path of the conflicts list.
        } else if start.is_some() {
            start = None;
            in_conflicts = false;
        }
    }
    start.map_or(0, |start| lines.len() - start)
}

/// The lines of the final trailer block of `body` (a message without its subject), as Git's
/// `find_trailer_block_start` finds it; empty when there is none. Lines from a scissors line on
/// are set aside first (Git's `wt_status_locate_end`).
fn final_trailer_block<'a>(lines: &'a [&'a str]) -> &'a [&'a str] {
    let cut = lines
        .iter()
        .position(|line| *line == SCISSORS)
        .unwrap_or(lines.len());
    let end = cut - ignored_tail(&lines[..cut]);
    let (mut only_spaces, mut recognized) = (true, false);
    let (mut trailers, mut others, mut continuations) = (0usize, 0usize, 0usize);
    let mut at = end;
    let start = loop {
        // The top of the body stands for the blank line after the subject.
        let Some(line) = at.checked_sub(1).map(|before| lines[before]) else {
            if only_spaces {
                return &[];
            }
            others += continuations;
            break 0;
        };
        at -= 1;
        if is_comment(line) {
            others += continuations;
            continuations = 0;
            continue;
        }
        if is_git_blank(line) {
            if only_spaces {
                continue;
            }
            others += continuations;
            break at + 1;
        }
        only_spaces = false;
        if GIT_GENERATED_PREFIXES.iter().any(|p| line.starts_with(p)) {
            trailers += 1;
            continuations = 0;
            recognized = true;
        } else if trailer_separator(line).is_some_and(|s| s >= 1) && !starts_with_space(line) {
            trailers += 1;
            continuations = 0;
        } else if starts_with_space(line) {
            continuations += 1;
        } else {
            others += 1 + continuations;
            continuations = 0;
        }
    };
    let is_block = (recognized && trailers * 3 >= others) || (trailers > 0 && others == 0);
    if is_block { &lines[start..end] } else { &[] }
}

/// The values of the trailers keyed `key` (in any case) in the final trailer block of `body`,
/// unfolded and trimmed, in order.
fn trailer_values(body: &str, key: &str) -> Vec<String> {
    if body.is_empty() {
        return Vec::new();
    }
    let lines: Vec<&str> = body.split('\n').collect();
    let mut values = Vec::new();
    // The value of the item being read, if it is one of `key`.
    let mut current: Option<String> = None;
    for line in final_trailer_block(&lines) {
        // A comment line, like any line that is not a trailer, ends the trailer before it.
        if starts_with_space(line) {
            if let Some(value) = &mut current {
                value.truncate(value.trim_end().len());
                value.push(' ');
                value.push_str(line.trim());
            }
            continue;
        }
        if let Some(value) = current.take() {
            values.push(value.trim().to_string());
        }
        current = trailer_separator(line)
            .filter(|&s| s >= 1 && line[..s].trim_end().eq_ignore_ascii_case(key))
            .map(|s| line[s + 1..].trim().to_string());
    }
    if let Some(value) = current {
        values.push(value.trim().to_string());
    }
    values
}

/// `Name <email>`, `Name` or `<email>`; `None` when there is nothing to name. An empty address
/// (`Name <>`) is no address.
fn co_author(value: &str) -> Option<CoAuthor> {
    let value = value.trim();
    let bracketed = value
        .rfind('>')
        .and_then(|close| value[..close].rfind('<').map(|open| (open, close)));
    let (name, email) = match bracketed {
        Some((open, close)) => (value[..open].trim(), value[open + 1..close].trim()),
        None => (value, ""),
    };
    let email = (!email.is_empty()).then(|| email.to_string());
    let name = match (name.is_empty(), &email) {
        (false, _) => name.to_string(),
        (true, Some(email)) => email.clone(),
        (true, None) => return None,
    };
    Some(CoAuthor { name, email })
}

fn strip_cr(line: &[u8]) -> &[u8] {
    line.strip_suffix(b"\r").unwrap_or(line)
}

/// The encoding an `encoding` header names.
fn message_encoding(value: &[u8]) -> MessageEncoding {
    let name = String::from_utf8_lossy(value);
    let normal: String = name
        .chars()
        .filter(|c| !matches!(c, '-' | '_' | ' '))
        .map(|c| c.to_ascii_lowercase())
        .collect();
    match normal.as_str() {
        "" | "utf8" => MessageEncoding::Utf8,
        "iso88591" | "latin1" | "l1" => MessageEncoding::Latin1,
        _ => MessageEncoding::Other(name.trim().to_string()),
    }
}

/// Decodes `bytes` as the commit says; sets `lossy` when characters had to be replaced.
fn decode<'a>(bytes: &'a [u8], encoding: &MessageEncoding, lossy: &mut bool) -> Cow<'a, str> {
    if *encoding == MessageEncoding::Latin1 {
        return match std::str::from_utf8(bytes) {
            Ok(text) if bytes.is_ascii() => Cow::Borrowed(text),
            _ => Cow::Owned(bytes.iter().map(|&b| char::from(b)).collect()),
        };
    }
    let text = String::from_utf8_lossy(bytes);
    if matches!(text, Cow::Owned(_)) {
        *lossy = true;
    }
    text
}

/// `bytes` without a character that is cut off at its end.
fn without_partial_character(bytes: &[u8]) -> &[u8] {
    let n = bytes.len();
    for back in 1..=n.min(4) {
        let byte = bytes[n - back];
        if byte & 0xc0 == 0x80 {
            continue; // a continuation byte: look further back for its lead
        }
        let needed = match byte {
            0xc0..=0xdf => 2,
            0xe0..=0xef => 3,
            0xf0..=0xf7 => 4,
            _ => 1,
        };
        return if needed > back {
            &bytes[..n - back]
        } else {
            bytes
        };
    }
    bytes
}

/// `Name <email> time offset`, as far as it can be read.
fn signature(text: &str) -> Signature {
    let Some(close) = text.rfind('>') else {
        return Signature {
            name: text.trim().to_string(),
            ..Signature::default()
        };
    };
    let open = text[..close].rfind('<').unwrap_or(close);
    let mut rest = text[close + 1..].split_whitespace();
    Signature {
        name: text[..open].trim_end().to_string(),
        email: text.get(open + 1..close).unwrap_or("").to_string(),
        time: rest.next().and_then(|t| t.parse().ok()).unwrap_or(0),
        utc_offset_minutes: rest.next().and_then(utc_offset).unwrap_or(0),
    }
}

/// `+0530` as 330 and `-0800` as -480.
fn utc_offset(text: &str) -> Option<i16> {
    let (sign, digits) = match text.as_bytes().first()? {
        b'+' => (1, &text[1..]),
        b'-' => (-1, &text[1..]),
        _ => return None,
    };
    if digits.len() != 4 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let hours: i16 = digits[..2].parse().ok()?;
    let minutes: i16 = digits[2..].parse().ok()?;
    Some(sign * (hours * 60 + minutes))
}

fn is_blank(line: &str) -> bool {
    line.trim().is_empty()
}

/// The subject (the first paragraph on one line, as `git log --format=%s` makes it) and the body.
fn split_message(text: &str) -> (String, String) {
    let mut lines = text.split('\n').peekable();
    while lines.next_if(|line| is_blank(line)).is_some() {}
    let mut subject = String::new();
    while let Some(line) = lines.next_if(|line| !is_blank(line)) {
        if !subject.is_empty() {
            subject.push(' ');
        }
        subject.push_str(line.trim_end());
    }
    while lines.next_if(|line| is_blank(line)).is_some() {}
    let mut body = String::new();
    for line in lines {
        if !body.is_empty() {
            body.push('\n');
        }
        body.push_str(line);
    }
    body.truncate(body.trim_end().len());
    (subject, body)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
    const P1: &str = "1111111111111111111111111111111111111111";
    const P2: &str = "2222222222222222222222222222222222222222";

    fn id(hex: &str) -> ObjectId {
        ObjectId::from_hex(hex).unwrap()
    }

    fn object(headers: &str, message: &str) -> Vec<u8> {
        format!("tree {TREE}\n{headers}\n{message}").into_bytes()
    }

    const IDENTITIES: &str = "author Ada Lovelace <ada@example.org> 1700000000 +0530\n\
                              committer Grace Hopper <grace@example.org> 1700003600 -0800\n";

    #[test]
    fn the_tree_parents_author_and_committer_are_read() {
        let headers = format!("parent {P1}\nparent {P2}\n{IDENTITIES}");
        let c = CommitObject::parse(&object(&headers, "Subject\n\nBody text\n"), false);
        assert_eq!(c.tree, Some(id(TREE)));
        assert_eq!(c.parents, [id(P1), id(P2)]);
        assert_eq!(
            c.author,
            Some(Signature {
                name: "Ada Lovelace".into(),
                email: "ada@example.org".into(),
                time: 1_700_000_000,
                utc_offset_minutes: 330,
            })
        );
        assert_eq!(
            c.committer,
            Some(Signature {
                name: "Grace Hopper".into(),
                email: "grace@example.org".into(),
                time: 1_700_003_600,
                utc_offset_minutes: -480,
            })
        );
        assert_eq!(c.encoding, MessageEncoding::Utf8);
        assert!(!c.truncated && !c.lossy);
    }

    #[test]
    fn a_root_commit_has_no_parents() {
        let c = CommitObject::parse(&object(IDENTITIES, "Init\n"), false);
        assert!(c.parents.is_empty());
        assert_eq!(c.subject, "Init");
    }

    #[test]
    fn the_subject_is_the_first_paragraph_on_one_line_and_the_rest_is_the_body() {
        let c = CommitObject::parse(
            &object(
                IDENTITIES,
                "Fix the thing\nthat was broken   \n\nFirst body line\n\n  indented\nlast\n\n\n",
            ),
            false,
        );
        assert_eq!(c.subject, "Fix the thing that was broken");
        assert_eq!(c.body, "First body line\n\n  indented\nlast");
    }

    #[test]
    fn a_message_without_a_body_has_an_empty_body() {
        let c = CommitObject::parse(&object(IDENTITIES, "Only a subject"), false);
        assert_eq!(c.subject, "Only a subject");
        assert_eq!(c.body, "");
    }

    #[test]
    fn leading_blank_lines_of_the_message_are_skipped() {
        let c = CommitObject::parse(&object(IDENTITIES, "\n\nSubject\n\nBody\n"), false);
        assert_eq!(c.subject, "Subject");
        assert_eq!(c.body, "Body");
    }

    #[test]
    fn crlf_line_ends_read_as_line_feeds() {
        let c = CommitObject::parse(
            &object(
                IDENTITIES,
                "Subject\r\nsecond\r\n\r\nBody one\r\nBody two\r\n",
            ),
            false,
        );
        assert_eq!(c.subject, "Subject second");
        assert_eq!(c.body, "Body one\nBody two");
    }

    #[test]
    fn crlf_in_a_header_line_does_not_leak_into_the_values() {
        let bytes =
            format!("tree {TREE}\r\nparent {P1}\r\nauthor A <a@b> 5 +0100\r\n\r\nSubject\r\n");
        let c = CommitObject::parse(bytes.as_bytes(), false);
        assert_eq!(c.tree, Some(id(TREE)));
        assert_eq!(c.parents, [id(P1)]);
        assert_eq!(c.author.unwrap().email, "a@b");
    }

    #[test]
    fn a_signature_and_a_mergetag_are_skipped_with_all_their_continuation_lines() {
        let headers = format!(
            "parent {P1}\nparent {P2}\n{IDENTITIES}gpgsig -----BEGIN PGP SIGNATURE-----\n \n abc\n parent {P2}\n -----END PGP SIGNATURE-----\nmergetag object {P2}\n type commit\n tag v1\n \n tag message\n"
        );
        let c = CommitObject::parse(&object(&headers, "Merge it\n\nBody\n"), false);
        assert_eq!(
            c.parents,
            [id(P1), id(P2)],
            "a continuation line is no header"
        );
        assert_eq!(c.subject, "Merge it");
        assert_eq!(c.body, "Body");
    }

    #[test]
    fn a_latin_1_message_is_decoded_exactly() {
        let mut bytes = object(&format!("{IDENTITIES}encoding ISO-8859-1\n"), "Caf\u{0}\n");
        let at = bytes.len() - 2;
        bytes[at] = 0xe9; // e acute in Latin-1
        let c = CommitObject::parse(&bytes, false);
        assert_eq!(c.encoding, MessageEncoding::Latin1);
        assert_eq!(c.subject, "Caf\u{e9}");
        assert!(!c.lossy);
    }

    #[test]
    fn the_common_spellings_of_latin_1_are_recognised() {
        for name in [
            "iso-8859-1",
            "ISO8859-1",
            "latin1",
            "Latin-1",
            "l1",
            "ISO_8859-1",
        ] {
            let c = CommitObject::parse(
                &object(&format!("{IDENTITIES}encoding {name}\n"), "x\n"),
                false,
            );
            assert_eq!(c.encoding, MessageEncoding::Latin1, "{name}");
        }
        for name in ["utf-8", "UTF8", "utf8"] {
            let c = CommitObject::parse(
                &object(&format!("{IDENTITIES}encoding {name}\n"), "x\n"),
                false,
            );
            assert_eq!(c.encoding, MessageEncoding::Utf8, "{name}");
        }
    }

    #[test]
    fn another_encoding_is_shown_as_lossy_utf_8_and_named() {
        let mut bytes = object(&format!("{IDENTITIES}encoding Shift_JIS\n"), "ab\u{0}c\n");
        let at = bytes.len() - 3;
        bytes[at] = 0x93; // not valid UTF-8 on its own
        let c = CommitObject::parse(&bytes, false);
        assert_eq!(c.encoding, MessageEncoding::Other("Shift_JIS".into()));
        assert_eq!(c.subject, "ab\u{fffd}c");
        assert!(c.lossy);
    }

    #[test]
    fn another_encoding_with_ascii_only_text_is_not_lossy() {
        let c = CommitObject::parse(
            &object(&format!("{IDENTITIES}encoding Shift_JIS\n"), "plain\n"),
            false,
        );
        assert_eq!(c.encoding, MessageEncoding::Other("Shift_JIS".into()));
        assert!(!c.lossy);
    }

    #[test]
    fn invalid_utf_8_is_replaced_and_flagged() {
        let mut bytes = object(IDENTITIES, "bad\u{0}byte\n");
        let at = bytes.len() - 6;
        bytes[at] = 0xff;
        let c = CommitObject::parse(&bytes, false);
        assert_eq!(c.subject, "bad\u{fffd}byte");
        assert!(c.lossy);
    }

    #[test]
    fn names_are_decoded_like_the_message() {
        let mut bytes =
            format!("tree {TREE}\nauthor Ren\u{0} <r@x> 5 +0000\nencoding latin1\n\nS\n")
                .into_bytes();
        let at = bytes.iter().position(|&b| b == 0).unwrap();
        bytes[at] = 0xe9;
        let c = CommitObject::parse(&bytes, false);
        assert_eq!(c.author.unwrap().name, "Ren\u{e9}");
    }

    #[test]
    fn a_missing_blank_line_means_no_message() {
        let bytes = format!("tree {TREE}\nauthor A <a@b> 5 +0100\n");
        let c = CommitObject::parse(bytes.as_bytes(), false);
        assert_eq!(c.subject, "");
        assert_eq!(c.body, "");
        assert_eq!(c.author.unwrap().name, "A");
    }

    #[test]
    fn empty_and_garbage_input_does_not_panic() {
        for bytes in [
            &b""[..],
            b"\n",
            b"\n\n",
            b"hello",
            b"tree",
            b"parent zz\n\nx",
            b"\xff\xfe\n\n",
        ] {
            let c = CommitObject::parse(bytes, false);
            assert!(c.parents.is_empty());
        }
    }

    #[test]
    fn a_bad_parent_line_is_skipped_and_the_good_ones_kept() {
        let headers = format!("parent nothex\nparent {P1}\nparent {}\n", "3".repeat(39));
        let c = CommitObject::parse(&object(&headers, "x\n"), false);
        assert_eq!(c.parents, [id(P1)]);
    }

    #[test]
    fn a_signature_line_with_odd_parts_still_gives_what_can_be_read() {
        let bytes = format!("tree {TREE}\nauthor Name <> 12 +0100\ncommitter just a name\n\nS\n");
        let c = CommitObject::parse(bytes.as_bytes(), false);
        let author = c.author.unwrap();
        assert_eq!((author.name.as_str(), author.email.as_str()), ("Name", ""));
        assert_eq!(author.time, 12);
        let committer = c.committer.unwrap();
        assert_eq!(committer.name, "just a name");
        assert_eq!(committer.time, 0);
        assert_eq!(committer.utc_offset_minutes, 0);
    }

    #[test]
    fn a_name_may_contain_angle_brackets_and_the_email_is_the_last_pair() {
        let bytes = format!("tree {TREE}\nauthor A <b> C <c@d> 7 -0130\n\nS\n");
        let a = CommitObject::parse(bytes.as_bytes(), false).author.unwrap();
        assert_eq!(a.name, "A <b> C");
        assert_eq!(a.email, "c@d");
        assert_eq!(a.utc_offset_minutes, -90);
    }

    #[test]
    fn a_very_long_message_is_cut_and_flagged_on_a_character_boundary() {
        let line = "\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\n"; // 8 two-byte letters
        let mut message = String::from("Subject\n\n");
        while message.len() < MAX_MESSAGE_BYTES * 2 {
            message.push_str(line);
        }
        let c = CommitObject::parse(&object(IDENTITIES, &message), false);
        assert!(c.truncated);
        assert!(
            !c.lossy,
            "a cut inside a letter must not leave a replacement character"
        );
        assert!(c.body.len() <= MAX_MESSAGE_BYTES);
        assert!(c.body.len() > MAX_MESSAGE_BYTES - 64);
        assert!(!c.body.contains('\u{fffd}'));
    }

    #[test]
    fn a_message_at_the_limit_is_not_flagged() {
        let message = format!("S\n\n{}", "x".repeat(MAX_MESSAGE_BYTES - 3));
        let c = CommitObject::parse(&object(IDENTITIES, &message), false);
        assert!(!c.truncated);
        assert_eq!(c.body.len(), MAX_MESSAGE_BYTES - 3);
    }

    #[test]
    fn an_object_that_was_not_read_to_its_end_is_flagged_truncated() {
        let c = CommitObject::parse(&object(IDENTITIES, "Subject\n\nBody"), true);
        assert!(c.truncated);
        assert_eq!(c.body, "Body");
    }

    // ---- co-authors ------------------------------------------------------------------------

    fn with_body(body: &str) -> CommitObject {
        CommitObject {
            subject: "Subject".into(),
            body: body.into(),
            ..CommitObject::default()
        }
    }

    fn person(name: &str, email: Option<&str>) -> CoAuthor {
        CoAuthor {
            name: name.into(),
            email: email.map(Into::into),
        }
    }

    fn known(body: &str) -> Vec<CoAuthor> {
        match with_body(body).co_authors() {
            CoAuthors::Known(people) => people,
            CoAuthors::MessageTruncated => panic!("not truncated"),
        }
    }

    #[test]
    fn a_body_of_trailers_names_its_co_authors_in_order() {
        assert_eq!(
            known(
                "Co-authored-by: Ada Lovelace <ada@example.org>\nCo-authored-by: Grace Hopper <grace@example.org>"
            ),
            [
                person("Ada Lovelace", Some("ada@example.org")),
                person("Grace Hopper", Some("grace@example.org")),
            ]
        );
    }

    #[test]
    fn the_key_is_read_without_regard_to_case_or_space_before_the_colon() {
        assert_eq!(
            known(
                "co-authored-by: A <a@x>\nCO-AUTHORED-BY: B <b@x>\nCo-Authored-By : C <c@x>\nCo-authored-by:D <d@x>"
            ),
            [
                person("A", Some("a@x")),
                person("B", Some("b@x")),
                person("C", Some("c@x")),
                person("D", Some("d@x")),
            ]
        );
    }

    /// `Name <>` gives no address: an empty email is no email.
    #[test]
    fn a_trailer_without_an_email_still_names_someone() {
        assert_eq!(
            known(
                "Co-authored-by: Ada Lovelace\nCo-authored-by: <only@mail>\nCo-authored-by: Bea <>"
            ),
            [
                person("Ada Lovelace", None),
                person("only@mail", Some("only@mail")),
                person("Bea", None),
            ]
        );
    }

    #[test]
    fn duplicates_are_named_once_where_they_first_appear() {
        assert_eq!(
            known(
                "Co-authored-by: Ada <ada@x>\nCo-authored-by: Bob <bob@x>\n\
                 Co-authored-by: Ada <ada@x>\nCo-authored-by: Ada L. <ADA@X>\n\
                 Co-authored-by: Bob\nCo-authored-by: Cy"
            ),
            [
                person("Ada", Some("ada@x")),
                person("Bob", Some("bob@x")),
                person("Cy", None)
            ]
        );
    }

    #[test]
    fn other_trailers_are_not_co_authors() {
        assert_eq!(
            known("Signed-off-by: S <s@x>\nReviewed-by: R <r@x>\nCo-authored-by: C <c@x>"),
            [person("C", Some("c@x"))]
        );
    }

    #[test]
    fn only_the_final_paragraph_can_hold_trailers() {
        assert_eq!(
            known("Co-authored-by: Early <e@x>\n\nSome closing words."),
            []
        );
        assert_eq!(
            known("Co-authored-by: Early <e@x>\n\nCo-authored-by: Late <l@x>"),
            [person("Late", Some("l@x"))]
        );
    }

    #[test]
    fn a_final_paragraph_with_prose_is_no_trailer_block_unless_git_wrote_part_of_it() {
        assert_eq!(known("Some words\nCo-authored-by: C <c@x>"), []);
        // A Git-made trailer and at least a quarter of the lines trailers: a trailer block.
        assert_eq!(
            known("Some words\nSigned-off-by: S <s@x>\nCo-authored-by: C <c@x>"),
            [person("C", Some("c@x"))]
        );
        assert_eq!(
            known("w1\nw2\nw3\nw4\nSigned-off-by: S <s@x>\nCo-authored-by: C <c@x>"),
            [person("C", Some("c@x"))],
            "two trailers and four other lines: 2 x 3 >= 4"
        );
        assert_eq!(
            known("w1\nw2\nw3\nw4\nw5\nw6\nw7\nSigned-off-by: S <s@x>\nCo-authored-by: C <c@x>"),
            [],
            "two trailers and seven other lines"
        );
        assert_eq!(
            known("Prose\n(cherry picked from commit 1234)\nCo-authored-by: C <c@x>"),
            [person("C", Some("c@x"))]
        );
    }

    #[test]
    fn a_folded_trailer_is_unfolded() {
        assert_eq!(
            known("Co-authored-by: Ada\n  Lovelace <ada@x>\nCo-authored-by: B <b@x>"),
            [
                person("Ada Lovelace", Some("ada@x")),
                person("B", Some("b@x"))
            ]
        );
    }

    #[test]
    fn lines_that_are_not_trailers_name_nobody() {
        assert_eq!(known("Co-authored-by Ada <a@x>"), []);
        assert_eq!(known("Co authored-by: Ada <a@x>"), []);
        assert_eq!(known(" Co-authored-by: Ada <a@x>"), []);
        assert_eq!(known("Co-authored-by:"), []);
        assert_eq!(known("Co-authored-by:   "), []);
    }

    #[test]
    fn no_body_means_no_co_authors_and_the_subject_never_holds_trailers() {
        let commit = CommitObject {
            subject: "Co-authored-by: A <a@x>".into(),
            ..CommitObject::default()
        };
        assert_eq!(commit.co_authors(), CoAuthors::Known(Vec::new()));
        assert_eq!(known(""), []);
    }

    #[test]
    fn a_truncated_message_says_so_instead_of_guessing() {
        let commit = CommitObject {
            truncated: true,
            ..with_body("Co-authored-by: A <a@x>")
        };
        assert_eq!(commit.co_authors(), CoAuthors::MessageTruncated);
    }

    /// Git's own reading of the final trailer block: `git log
    /// --format=%(trailers:key=Co-authored-by,valueonly,unfold)`, against the parse of the same
    /// commit object.
    #[test]
    fn the_trailer_block_is_the_one_git_finds() {
        use crate::test_support::{TempDir, git};
        let dir = TempDir::new("co-authors-git");
        let root = dir.path().join("r");
        std::fs::create_dir_all(&root).unwrap();
        git(&root, ["init", "-q"]);
        let messages = [
            "S\n\nCo-authored-by: A <a@x>\nCo-authored-by: B\n",
            "S\n\nCo-authored-by: Early <e@x>\n\nClosing words.\n",
            "S\n\nWords\nCo-authored-by: C <c@x>\n",
            "S\n\nWords\nSigned-off-by: S <s@x>\nCo-authored-by: C <c@x>\n",
            "S\n\nw1\nw2\nw3\nw4\nw5\nw6\nw7\nSigned-off-by: S <s@x>\nCo-authored-by: C <c@x>\n",
            "S\n\nw\n(cherry picked from commit 1234)\nCo-authored-by: C <c@x>\n",
            "S\n\nCo-authored-by: Ada\n  Lovelace <ada@x>\nco-AUTHORED-by : B <b@x>\n",
            "S\n\nCo-authored-by Ada <a@x>\n",
            "S\n\nBody\n\nCo-authored-by: A <a@x>\n# a comment\nCo-authored-by: B <b@x>\n# end\n",
            "S\n\nCo-authored-by: A <a@x>\n\nConflicts:\n\tfile.txt\n",
            "Co-authored-by: Subject <s@x>\n",
            "S\nCo-authored-by: Same paragraph <s@x>\n",
            // Git's blank lines and continuations know only ASCII white space: a line of a
            // no-break space is prose, a line starting with a carriage return continues.
            "S\n\nCo-authored-by: Early <e@x>\n\u{a0}\nCo-authored-by: Late <l@x>\n",
            "S\n\nCo-authored-by: A\n\rB <b@x>\n",
            // A comment line ends the trailer before it: what follows does not continue it.
            "S\n\nSigned-off-by: S <s@x>\nCo-authored-by: A\n# c\n  B <b@x>\n",
            // Everything from the scissors line on is set aside, as `git commit` would cut it.
            "S\n\nCo-authored-by: A\n# ------------------------ >8 ------------------------\nfoo\n",
        ];
        for message in messages {
            let file = dir.path().join("message.txt");
            std::fs::write(&file, message).unwrap();
            let file = file.to_str().unwrap();
            git(
                &root,
                [
                    "commit",
                    "-q",
                    "--allow-empty",
                    "--cleanup=verbatim",
                    "-F",
                    file,
                ],
            );
            let object = git(&root, ["cat-file", "commit", "HEAD"]);
            let parsed = CommitObject::parse(object.as_bytes(), false);
            let ours: Vec<String> = match parsed.co_authors() {
                CoAuthors::Known(people) => people
                    .iter()
                    .map(|p| match &p.email {
                        Some(email) => format!("{} <{email}>", p.name),
                        None => p.name.clone(),
                    })
                    .collect(),
                CoAuthors::MessageTruncated => panic!("not truncated"),
            };
            let theirs = git(
                &root,
                [
                    "log",
                    "-1",
                    "--format=%(trailers:key=Co-authored-by,valueonly,unfold,separator=%x0a)",
                ],
            );
            let theirs: Vec<&str> = theirs.lines().filter(|l| !l.is_empty()).collect();
            assert_eq!(ours, theirs, "{message:?}");
        }
    }

    #[test]
    fn heap_bytes_counts_the_text_and_the_parents() {
        let headers = format!("parent {P1}\n{IDENTITIES}");
        let c = CommitObject::parse(&object(&headers, "Subject\n\nBody\n"), false);
        assert!(c.heap_bytes() >= "Subject".len() + "Body".len() + 20);
        assert!(c.heap_bytes() < 1000);
    }
}
