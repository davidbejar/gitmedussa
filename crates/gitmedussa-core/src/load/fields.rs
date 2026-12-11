//! Reads the NUL-terminated fields of `git log -z` output from a byte stream.
//!
//! The reader never waits for more than one field: a read returns what the pipe has, and a field
//! is handed out the moment its NUL arrives. It tells the caller when its buffer is drained, so
//! the caller can send the rows it has before the next read blocks.

use std::io::{self, Read};

/// What [`FieldReader::next_field`] found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Field {
    /// A complete field was appended to the output. `truncated` is true when it was longer than
    /// the cap: the rest was skipped.
    Complete { truncated: bool },
    /// The stream ended at a field boundary.
    End,
}

/// Splits a byte stream into NUL-terminated fields.
pub(crate) struct FieldReader<R> {
    src: R,
    buf: Vec<u8>,
    pos: usize,
    end: usize,
}

impl<R: Read> FieldReader<R> {
    /// A reader that reads `src` in blocks of up to `block` bytes.
    pub(crate) fn new(src: R, block: usize) -> FieldReader<R> {
        FieldReader {
            src,
            buf: vec![0; block.max(1)],
            pos: 0,
            end: 0,
        }
    }

    /// The source, for a caller that has to wait on it.
    pub(crate) fn source_mut(&mut self) -> &mut R {
        &mut self.src
    }

    /// Gives the source back, dropping what was read but not handed out.
    pub(crate) fn into_inner(self) -> R {
        self.src
    }

    /// True when every byte read so far has been handed out: the next field needs a new read,
    /// which may block.
    pub(crate) fn is_drained(&self) -> bool {
        self.pos == self.end
    }

    /// Appends the next field to `out`, at most `cap` bytes of it (the rest of a longer field is
    /// read and dropped). An end of stream inside a field is an `UnexpectedEof` error.
    pub(crate) fn next_field(&mut self, out: &mut Vec<u8>, cap: usize) -> io::Result<Field> {
        let start = out.len();
        let mut truncated = false;
        let mut started = false;
        loop {
            if self.pos == self.end {
                let n = match self.src.read(&mut self.buf) {
                    Ok(n) => n,
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    Err(e) => return Err(e),
                };
                if n == 0 {
                    return if started {
                        Err(io::ErrorKind::UnexpectedEof.into())
                    } else {
                        Ok(Field::End)
                    };
                }
                self.pos = 0;
                self.end = n.min(self.buf.len());
            }
            let chunk = self.buf.get(self.pos..self.end).unwrap_or_default();
            let (piece, found) = match chunk.iter().position(|&b| b == 0) {
                Some(i) => (chunk.get(..i).unwrap_or_default(), true),
                None => (chunk, false),
            };
            let room = cap.saturating_sub(out.len() - start);
            let take = piece.len().min(room);
            out.extend_from_slice(piece.get(..take).unwrap_or_default());
            truncated |= take < piece.len();
            started = true;
            if found {
                self.pos += piece.len() + 1;
                return Ok(Field::Complete { truncated });
            }
            self.pos = self.end;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// A reader that returns at most `n` bytes per call, like a slow pipe.
    struct Dribble<R>(R, usize);
    impl<R: Read> Read for Dribble<R> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let n = buf.len().min(self.1);
            self.0.read(&mut buf[..n])
        }
    }

    fn all(data: &[u8], block: usize, cap: usize) -> io::Result<Vec<(Vec<u8>, bool)>> {
        let mut r = FieldReader::new(Cursor::new(data.to_vec()), block);
        let mut got = Vec::new();
        loop {
            let mut out = Vec::new();
            match r.next_field(&mut out, cap)? {
                Field::Complete { truncated } => got.push((out, truncated)),
                Field::End => return Ok(got),
            }
        }
    }

    #[test]
    fn fields_are_split_at_nul() {
        let got = all(b"ab\0\0c\0", 64, 100).unwrap();
        let fields: Vec<&[u8]> = got.iter().map(|(f, _)| f.as_slice()).collect();
        assert_eq!(fields, [&b"ab"[..], b"", b"c"]);
    }

    #[test]
    fn an_empty_stream_is_the_end() {
        assert_eq!(all(b"", 8, 100).unwrap(), vec![]);
    }

    #[test]
    fn the_block_size_does_not_change_the_fields() {
        let data = b"first field\0second\0\0a longer third field here\0";
        let expected = all(data, 1024, 100).unwrap();
        for block in [1, 2, 3, 5, 7, 16] {
            assert_eq!(all(data, block, 100).unwrap(), expected, "block {block}");
        }
        let mut r = FieldReader::new(Dribble(Cursor::new(data.to_vec()), 3), 1024);
        let mut out = Vec::new();
        assert_eq!(
            r.next_field(&mut out, 100).unwrap(),
            Field::Complete { truncated: false }
        );
        assert_eq!(out, b"first field");
    }

    #[test]
    fn a_field_longer_than_the_cap_is_cut_and_flagged() {
        let got = all(b"abcdefghij\0xy\0", 4, 3).unwrap();
        assert_eq!(got, vec![(b"abc".to_vec(), true), (b"xy".to_vec(), false)]);
    }

    #[test]
    fn the_cap_counts_from_where_the_field_starts_in_the_output() {
        let mut r = FieldReader::new(Cursor::new(b"abcdef\0".to_vec()), 64);
        let mut out = b"keep".to_vec();
        assert_eq!(
            r.next_field(&mut out, 2).unwrap(),
            Field::Complete { truncated: true }
        );
        assert_eq!(out, b"keepab");
    }

    #[test]
    fn a_stream_that_ends_inside_a_field_is_unexpected_eof() {
        let err = all(b"ab\0cd", 64, 100).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::UnexpectedEof);
    }

    #[test]
    fn it_reports_when_everything_read_has_been_handed_out() {
        let mut r = FieldReader::new(Cursor::new(b"a\0b\0".to_vec()), 64);
        assert!(r.is_drained(), "nothing read yet");
        let mut out = Vec::new();
        r.next_field(&mut out, 10).unwrap();
        assert!(!r.is_drained(), "b is still buffered");
        r.next_field(&mut out, 10).unwrap();
        assert!(r.is_drained());
    }

    #[test]
    fn an_interrupted_read_is_retried() {
        struct Flaky(u8);
        impl Read for Flaky {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                self.0 += 1;
                match self.0 {
                    1 => Err(io::ErrorKind::Interrupted.into()),
                    2 => {
                        buf[..2].copy_from_slice(b"x\0");
                        Ok(2)
                    }
                    _ => Ok(0),
                }
            }
        }
        let mut r = FieldReader::new(Flaky(0), 8);
        let mut out = Vec::new();
        assert_eq!(
            r.next_field(&mut out, 10).unwrap(),
            Field::Complete { truncated: false }
        );
        assert_eq!(out, b"x");
    }

    #[test]
    fn a_read_error_is_passed_on() {
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::other("boom"))
            }
        }
        let mut r = FieldReader::new(Broken, 8);
        assert!(r.next_field(&mut Vec::new(), 10).is_err());
    }
}
