//! One commit as `git log -z` prints it: six NUL-terminated fields, in this order: object id,
//! parent ids (space separated), author date (`--date=raw`: seconds and offset), author name,
//! author email, subject. Every field ends with a NUL (the five `%x00` of the format and the
//! `-z` terminator), and none can contain one, so the record boundaries are certain whatever
//! the commit holds: tabs, carriage returns, control bytes and invalid UTF-8 included.

use std::io::Read;

use crate::error::Error;
use crate::load::fields::{Field, FieldReader};
use crate::oid::ObjectId;

/// The `--format` that produces the records (used with `-z --date=raw`).
pub(crate) const LOG_FORMAT: &str = "--format=%H%x00%P%x00%ad%x00%an%x00%ae%x00%s";

/// Fields per record.
pub(crate) const FIELD_COUNT: usize = 6;

/// Longest author name kept, in bytes. Longer names are cut (a hostile repository).
pub(crate) const NAME_CAP: usize = 1024;
/// Longest author email kept, in bytes.
pub(crate) const EMAIL_CAP: usize = 1024;
/// Longest subject kept, in bytes.
pub(crate) const SUBJECT_CAP: usize = 2048;
/// Longest parent list accepted, in bytes: about 25,000 parents. A longer one is an error.
pub(crate) const PARENTS_CAP: usize = 1 << 20;
/// Longest object id or date accepted, in bytes.
const SHORT_CAP: usize = 128;

/// The longest UTC offset kept, in minutes, either side of zero (a day less one minute).
const MAX_OFFSET_MINUTES: i32 = 24 * 60 - 1;

/// Why a record could not be read.
#[derive(Debug)]
pub(crate) enum RecordError {
    /// The output ended inside a record. If `git` died, its exit status says why, so the
    /// caller asks `git` first.
    Truncated,
    /// Something to tell the user: unreadable output, an unsupported repository, a read error.
    Fatal(Error),
}

/// One parsed commit, borrowing the reader's scratch space.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct RawCommit<'a> {
    pub(crate) id: ObjectId,
    pub(crate) parents: &'a [ObjectId],
    /// Author time in seconds since the epoch.
    pub(crate) time: i64,
    /// Author UTC offset in minutes, east positive, clamped to less than a day.
    pub(crate) utc_offset_minutes: i16,
    pub(crate) name: &'a [u8],
    pub(crate) email: &'a [u8],
    pub(crate) subject: &'a [u8],
}

/// Scratch space for reading records: reused, so reading a record allocates nothing once warm.
#[derive(Default)]
pub(crate) struct RecordReader {
    bytes: Vec<u8>,
    ends: [usize; FIELD_COUNT],
    parents: Vec<ObjectId>,
    id: Option<ObjectId>,
    time: i64,
    utc_offset_minutes: i16,
}

impl RecordReader {
    /// Reads the next record. `Ok(false)` when the stream ends cleanly before a record.
    pub(crate) fn read<R: Read>(
        &mut self,
        fields: &mut FieldReader<R>,
    ) -> Result<bool, RecordError> {
        const CAPS: [usize; FIELD_COUNT] = [
            SHORT_CAP,
            PARENTS_CAP,
            SHORT_CAP,
            NAME_CAP,
            EMAIL_CAP,
            SUBJECT_CAP,
        ];
        self.bytes.clear();
        self.id = None;
        let mut cut = [false; FIELD_COUNT];
        for (i, cap) in CAPS.iter().enumerate() {
            let outcome = fields.next_field(&mut self.bytes, *cap).map_err(|e| {
                if e.kind() == std::io::ErrorKind::UnexpectedEof {
                    RecordError::Truncated
                } else {
                    RecordError::Fatal(Error::git_io("git log", &e))
                }
            })?;
            match outcome {
                Field::Complete { truncated } => {
                    if let Some(flag) = cut.get_mut(i) {
                        *flag = truncated;
                    }
                    if let Some(end) = self.ends.get_mut(i) {
                        *end = self.bytes.len();
                    }
                }
                Field::End if i == 0 => return Ok(false),
                Field::End => return Err(RecordError::Truncated),
            }
        }
        let bad = |what: &str| RecordError::Fatal(Error::malformed_output("git log", what));
        if cut.iter().take(3).any(|&c| c) {
            return Err(bad("an id, parent list or date is too long"));
        }
        let id = ObjectId::from_hex_bytes(self.field(0))
            .map_err(|e| RecordError::Fatal(Error::object_id("git log", e)))?;
        self.parents.clear();
        let list = self
            .bytes
            .get(self.ends[0]..self.ends[1])
            .unwrap_or_default();
        for parent in list.split(|&b| b == b' ').filter(|p| !p.is_empty()) {
            let parent = ObjectId::from_hex_bytes(parent)
                .map_err(|e| RecordError::Fatal(Error::object_id("git log", e)))?;
            self.parents.push(parent);
        }
        let (time, offset) = parse_raw_date(self.field(2)).ok_or_else(|| bad("a bad date"))?;
        self.id = Some(id);
        self.time = time;
        self.utc_offset_minutes = offset;
        Ok(true)
    }

    /// Field `i` of the record just read.
    fn field(&self, i: usize) -> &[u8] {
        let start = match i {
            0 => 0,
            _ => self.ends.get(i - 1).copied().unwrap_or(0),
        };
        let end = self.ends.get(i).copied().unwrap_or(0);
        self.bytes.get(start..end).unwrap_or_default()
    }

    /// The record `read` just returned `Ok(true)` for.
    pub(crate) fn commit(&self) -> Option<RawCommit<'_>> {
        Some(RawCommit {
            id: self.id?,
            parents: &self.parents,
            time: self.time,
            utc_offset_minutes: self.utc_offset_minutes,
            name: self.field(3),
            email: self.field(4),
            subject: self.field(5),
        })
    }
}

/// Parses `git log --date=raw` output: `1700000000 +0530`. The time must be a number; a missing or
/// odd offset is zero; an absurd one is clamped.
pub(crate) fn parse_raw_date(text: &[u8]) -> Option<(i64, i16)> {
    let mut parts = text.split(|&b| b == b' ');
    let time = parse_i64(parts.next()?)?;
    let offset = parts.next().map_or(0, parse_offset);
    Some((time, offset))
}

/// An integer with an optional minus sign. Too many digits saturate; no digits is `None`.
fn parse_i64(text: &[u8]) -> Option<i64> {
    let (negative, digits) = match text.split_first() {
        Some((b'-', rest)) => (true, rest),
        _ => (false, text),
    };
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let mut value: i64 = 0;
    for d in digits {
        value = value.saturating_mul(10).saturating_add(i64::from(d - b'0'));
    }
    Some(if negative { -value } else { value })
}

/// `+0530` is 330 minutes, `-0800` is -480. Anything else is 0.
fn parse_offset(text: &[u8]) -> i16 {
    let (sign, digits) = match text.split_first() {
        Some((b'+', rest)) => (1, rest),
        Some((b'-', rest)) => (-1, rest),
        _ => return 0,
    };
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return 0;
    }
    let mut hhmm: i64 = 0;
    for d in digits {
        hhmm = hhmm.saturating_mul(10).saturating_add(i64::from(d - b'0'));
        hhmm = hhmm.min(99_999_999);
    }
    let minutes = (hhmm / 100).saturating_mul(60) + hhmm % 100;
    let minutes = minutes.min(i64::from(MAX_OFFSET_MINUTES));
    i16::try_from(sign * minutes).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const C: &str = "cccccccccccccccccccccccccccccccccccccccc";
    const D: &str = "dddddddddddddddddddddddddddddddddddddddd";

    fn oid(hex: &str) -> ObjectId {
        ObjectId::from_hex(hex).unwrap()
    }

    /// One record as Git prints it.
    fn record(
        id: &str,
        parents: &str,
        date: &str,
        name: &[u8],
        email: &[u8],
        subject: &[u8],
    ) -> Vec<u8> {
        let mut out = Vec::new();
        for part in [
            id.as_bytes(),
            parents.as_bytes(),
            date.as_bytes(),
            name,
            email,
            subject,
        ] {
            out.extend_from_slice(part);
            out.push(0);
        }
        out
    }

    fn simple(id: &str, parents: &str) -> Vec<u8> {
        record(
            id,
            parents,
            "1700000000 +0000",
            b"Ada",
            b"ada@example.com",
            b"Subject",
        )
    }

    fn reader(data: Vec<u8>) -> FieldReader<Cursor<Vec<u8>>> {
        FieldReader::new(Cursor::new(data), 64)
    }

    /// Reads one record and returns owned pieces.
    #[allow(clippy::type_complexity)]
    fn one(
        data: Vec<u8>,
    ) -> Result<Option<(ObjectId, Vec<ObjectId>, i64, i16, Vec<u8>, Vec<u8>, Vec<u8>)>, RecordError>
    {
        let mut fields = reader(data);
        let mut rec = RecordReader::default();
        if !rec.read(&mut fields)? {
            return Ok(None);
        }
        let c = rec.commit().unwrap();
        Ok(Some((
            c.id,
            c.parents.to_vec(),
            c.time,
            c.utc_offset_minutes,
            c.name.to_vec(),
            c.email.to_vec(),
            c.subject.to_vec(),
        )))
    }

    fn fatal(result: Result<impl std::fmt::Debug, RecordError>) -> Error {
        match result {
            Err(RecordError::Fatal(e)) => e,
            other => panic!("expected a fatal error, got {other:?}"),
        }
    }

    #[test]
    fn a_commit_with_one_parent() {
        let (id, parents, time, offset, name, email, subject) = one(record(
            A,
            B,
            "1700000000 +0530",
            b"Ada",
            b"ada@example.com",
            b"Fix it",
        ))
        .unwrap()
        .unwrap();
        assert_eq!(id, oid(A));
        assert_eq!(parents, [oid(B)]);
        assert_eq!((time, offset), (1_700_000_000, 330));
        assert_eq!(
            (name.as_slice(), email.as_slice(), subject.as_slice()),
            (&b"Ada"[..], &b"ada@example.com"[..], &b"Fix it"[..])
        );
    }

    #[test]
    fn a_root_commit_has_no_parents() {
        let r = one(simple(A, "")).unwrap().unwrap();
        assert!(r.1.is_empty());
    }

    #[test]
    fn a_merge_and_an_octopus_merge_keep_their_parents_in_order() {
        let r = one(simple(A, &format!("{B} {C}"))).unwrap().unwrap();
        assert_eq!(r.1, [oid(B), oid(C)]);
        let r = one(simple(A, &format!("{D} {B} {C}"))).unwrap().unwrap();
        assert_eq!(r.1, [oid(D), oid(B), oid(C)]);
    }

    #[test]
    fn many_parents() {
        let parents = vec![B; 500].join(" ");
        let r = one(simple(A, &parents)).unwrap().unwrap();
        assert_eq!(r.1.len(), 500);
    }

    #[test]
    fn an_empty_subject_and_empty_names() {
        let r = one(record(A, "", "0 +0000", b"", b"", b""))
            .unwrap()
            .unwrap();
        assert_eq!((r.4.len(), r.5.len(), r.6.len()), (0, 0, 0));
        assert_eq!(r.2, 0);
    }

    #[test]
    fn tabs_carriage_returns_unit_separators_and_odd_bytes_stay_in_their_field() {
        let subject = b"a\tb\r\x1f\x01\xff\xfe end";
        let r = one(record(A, "", "1 +0000", b"N\tame", b"e\x1f@x", subject))
            .unwrap()
            .unwrap();
        assert_eq!(r.4, b"N\tame");
        assert_eq!(r.5, b"e\x1f@x");
        assert_eq!(r.6, subject);
    }

    #[test]
    fn a_huge_author_name_and_subject_are_cut_not_refused() {
        let name = vec![b'n'; 10_000];
        let subject = vec![b's'; 100_000];
        let r = one(record(A, "", "1 +0000", &name, b"e", &subject))
            .unwrap()
            .unwrap();
        assert_eq!(r.4.len(), NAME_CAP);
        assert_eq!(r.6.len(), SUBJECT_CAP);
        assert_eq!(r.5, b"e");
    }

    #[test]
    fn a_record_after_a_huge_one_is_still_in_step() {
        let mut data = record(A, "", "1 +0000", &vec![b'n'; 50_000], b"e", b"s");
        data.extend(simple(B, ""));
        let mut fields = reader(data);
        let mut rec = RecordReader::default();
        assert!(rec.read(&mut fields).unwrap());
        assert!(rec.read(&mut fields).unwrap());
        assert_eq!(rec.commit().unwrap().id, oid(B));
        assert!(!rec.read(&mut fields).unwrap());
    }

    #[test]
    fn records_follow_each_other_to_a_clean_end() {
        let mut data = simple(A, B);
        data.extend(simple(B, ""));
        let mut fields = reader(data);
        let mut rec = RecordReader::default();
        assert!(rec.read(&mut fields).unwrap());
        assert_eq!(rec.commit().unwrap().id, oid(A));
        assert!(rec.read(&mut fields).unwrap());
        assert_eq!(rec.commit().unwrap().id, oid(B));
        assert!(!rec.read(&mut fields).unwrap());
    }

    #[test]
    fn an_empty_stream_has_no_record() {
        assert!(one(Vec::new()).unwrap().is_none());
    }

    #[test]
    fn a_stream_that_ends_inside_a_record_is_truncated() {
        let full = simple(A, B);
        for cut in [3, 41, 42, 60, full.len() - 3] {
            let r = one(full[..cut].to_vec());
            assert!(
                matches!(r, Err(RecordError::Truncated)),
                "cut at {cut}: {r:?}"
            );
        }
        // Cut exactly after a NUL, before the last field: also truncated.
        let last_nul = full.len() - "Subject\0".len();
        assert!(matches!(
            one(full[..last_nul].to_vec()),
            Err(RecordError::Truncated)
        ));
    }

    #[test]
    fn garbage_is_unreadable_output_not_a_panic() {
        let e = fatal(one(b"hello\0this is not\0a record\0at all\0 \0 \0".to_vec()));
        assert!(matches!(e, Error::MalformedOutput { .. }), "{e:?}");
        let e = fatal(one(b"\xff\xfe\0\0\0\0\0\0".to_vec()));
        assert!(matches!(e, Error::MalformedOutput { .. }), "{e:?}");
    }

    #[test]
    fn a_bad_parent_id_is_unreadable_output() {
        let e = fatal(one(simple(A, &format!("{B} nothex"))));
        assert!(matches!(e, Error::MalformedOutput { .. }), "{e:?}");
        let e = fatal(one(simple(A, "abc")));
        assert!(matches!(e, Error::MalformedOutput { .. }), "{e:?}");
    }

    #[test]
    fn a_sha256_id_is_an_unsupported_repository() {
        let long = "a".repeat(64);
        let e = fatal(one(simple(&long, "")));
        assert_eq!(
            e,
            Error::UnsupportedRepository(crate::error::UnsupportedReason::Sha256)
        );
        let e = fatal(one(simple(A, &long)));
        assert_eq!(
            e,
            Error::UnsupportedRepository(crate::error::UnsupportedReason::Sha256)
        );
    }

    #[test]
    fn a_parent_list_longer_than_the_cap_is_an_error() {
        let parents = vec![B; PARENTS_CAP / 41 + 10].join(" ");
        let e = fatal(one(simple(A, &parents)));
        assert!(matches!(e, Error::MalformedOutput { .. }), "{e:?}");
    }

    #[test]
    fn extra_spaces_between_parents_are_ignored() {
        let r = one(simple(A, &format!(" {B}  {C} "))).unwrap().unwrap();
        assert_eq!(r.1, [oid(B), oid(C)]);
    }

    #[test]
    fn raw_dates() {
        assert_eq!(
            parse_raw_date(b"1700000000 +0530"),
            Some((1_700_000_000, 330))
        );
        assert_eq!(
            parse_raw_date(b"1700000000 -0800"),
            Some((1_700_000_000, -480))
        );
        assert_eq!(parse_raw_date(b"-86400 +0000"), Some((-86_400, 0)));
        assert_eq!(parse_raw_date(b"0 +0000"), Some((0, 0)));
    }

    #[test]
    fn an_absurd_offset_is_clamped_and_an_odd_one_is_zero() {
        assert_eq!(parse_raw_date(b"5 +9999"), Some((5, 1439)));
        assert_eq!(parse_raw_date(b"5 -9999"), Some((5, -1439)));
        assert_eq!(parse_raw_date(b"5 +99999999999999999999"), Some((5, 1439)));
        assert_eq!(parse_raw_date(b"5"), Some((5, 0)));
        assert_eq!(parse_raw_date(b"5 junk"), Some((5, 0)));
        assert_eq!(parse_raw_date(b"5 +"), Some((5, 0)));
    }

    #[test]
    fn a_time_that_is_not_a_number_is_refused() {
        assert_eq!(parse_raw_date(b""), None);
        assert_eq!(parse_raw_date(b"abc +0000"), None);
        assert_eq!(parse_raw_date(b"- +0000"), None);
        assert_eq!(parse_raw_date(b" +0000"), None);
    }

    #[test]
    fn an_enormous_time_saturates() {
        let (t, _) = parse_raw_date(b"99999999999999999999999 +0000").unwrap();
        assert_eq!(t, i64::MAX);
    }

    #[test]
    fn a_record_with_a_garbage_date_is_unreadable_output() {
        let e = fatal(one(record(A, "", "yesterday", b"n", b"e", b"s")));
        assert!(matches!(e, Error::MalformedOutput { .. }), "{e:?}");
    }

    #[test]
    fn a_record_split_across_reads_at_any_byte_reads_the_same() {
        let mut data = record(A, &format!("{B} {C}"), "1 +0100", b"N\xff", b"e", b"s\r\n");
        data.extend(simple(B, ""));
        data.extend(record(C, D, "-5 -0230", b"", b"", &vec![b'x'; 300]));
        let read_all = |block: usize| {
            let mut fields = FieldReader::new(Cursor::new(data.clone()), block);
            let mut rec = RecordReader::default();
            let mut got = Vec::new();
            while rec.read(&mut fields).unwrap() {
                let c = rec.commit().unwrap();
                got.push(format!("{c:?}"));
            }
            got
        };
        let expected = read_all(data.len());
        assert_eq!(expected.len(), 3);
        for block in 1..data.len() {
            assert_eq!(read_all(block), expected, "block {block}");
        }
    }

    #[test]
    fn the_format_has_the_fields_the_parser_reads() {
        assert_eq!(LOG_FORMAT.matches("%x00").count(), FIELD_COUNT - 1);
    }
}
