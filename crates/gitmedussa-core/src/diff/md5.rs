//! A streamed MD5, for showing a checksum of a file without holding it in memory.

use std::fmt;
use std::io::{self, Read};

use md5::{Digest, Md5};

/// How many bytes are read from the source at a time.
pub const MD5_CHUNK_BYTES: usize = 64 * 1024;

/// An MD5 digest: 16 bytes.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md5Digest([u8; 16]);

impl Md5Digest {
    /// The 16 raw bytes.
    pub const fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }

    /// The 32 lower-case hex digits.
    pub fn to_hex(&self) -> String {
        const DIGITS: &[u8; 16] = b"0123456789abcdef";
        let mut text = String::with_capacity(32);
        for byte in self.0 {
            text.push(DIGITS[usize::from(byte >> 4)] as char);
            text.push(DIGITS[usize::from(byte & 0xf)] as char);
        }
        text
    }
}

impl fmt::Display for Md5Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl fmt::Debug for Md5Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Md5Digest({})", self.to_hex())
    }
}

/// Reads `source` to its end in chunks of [`MD5_CHUNK_BYTES`] and returns its MD5. Memory use is
/// one chunk, whatever the length of the source. An interrupted read is retried; any other read
/// error is returned.
pub fn md5_of_reader<R: Read>(mut source: R) -> io::Result<Md5Digest> {
    let mut hasher = Md5::new();
    let mut chunk = vec![0u8; MD5_CHUNK_BYTES];
    loop {
        match source.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => hasher.update(&chunk[..n]),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(Md5Digest(hasher.finalize().into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(data: &[u8]) -> String {
        md5_of_reader(data).unwrap().to_hex()
    }

    #[test]
    fn rfc_1321_test_vectors() {
        assert_eq!(hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hex(b"a"), "0cc175b9c0f1b6a831c399e269772661");
        assert_eq!(hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(hex(b"message digest"), "f96b697d7cb7938d525a2f31aaf161d0");
        assert_eq!(
            hex(
                b"12345678901234567890123456789012345678901234567890123456789012345678901234567890"
            ),
            "57edf4a22be3c955ac49da2e2107b67a"
        );
    }

    /// Hands out a few bytes at a time, and fails the first call with `Interrupted`.
    struct Dribble<'a> {
        data: &'a [u8],
        interrupted: bool,
    }

    impl Read for Dribble<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if !self.interrupted {
                self.interrupted = true;
                return Err(io::ErrorKind::Interrupted.into());
            }
            let n = self.data.len().min(buf.len()).min(7);
            buf[..n].copy_from_slice(&self.data[..n]);
            self.data = &self.data[n..];
            Ok(n)
        }
    }

    #[test]
    fn short_reads_and_interruptions_do_not_change_the_digest() {
        let data: Vec<u8> = (0..1000u32).map(|i| (i * 7) as u8).collect();
        let slow = Dribble {
            data: &data,
            interrupted: false,
        };
        assert_eq!(
            md5_of_reader(slow).unwrap(),
            md5_of_reader(&data[..]).unwrap()
        );
    }

    #[test]
    fn data_larger_than_a_chunk_is_streamed() {
        // 3 chunks and a bit. The reference value is the digest of the same bytes in one update.
        let data = vec![0x5au8; MD5_CHUNK_BYTES * 3 + 123];
        let whole: [u8; 16] = Md5::digest(&data).into();
        assert_eq!(md5_of_reader(&data[..]).unwrap().as_bytes(), &whole);
    }

    #[test]
    fn a_read_error_is_returned_after_one_read() {
        /// Fails the first read. A second read means the error was swallowed and retried: panic
        /// at once (a clean red) instead of looping for ever.
        struct Broken<'a>(&'a std::cell::Cell<u32>);
        impl Read for Broken<'_> {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                self.0.set(self.0.get() + 1);
                assert!(self.0.get() == 1, "read again after a fatal error");
                Err(io::Error::other("disk gone"))
            }
        }
        let calls = std::cell::Cell::new(0);
        let err = md5_of_reader(Broken(&calls)).unwrap_err();
        assert_eq!(err.to_string(), "disk gone");
        assert_eq!(calls.get(), 1);
    }

    #[test]
    fn display_is_lower_case_hex() {
        let d = md5_of_reader(&b"abc"[..]).unwrap();
        assert_eq!(d.to_string(), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(d.as_bytes()[0], 0x90);
    }
}
