//! A reader on a thread of its own, so that the consumer can wait for output with a time limit.
//!
//! The file history has to send what it has parsed when `git` goes quiet, not only when the next
//! byte arrives: an entry found early must not wait for a long walk to end. A blocking read cannot
//! be given a time limit, so the reads are done by a small thread that hands blocks over a channel
//! (a short one, so a consumer that is slow holds `git` back through the full pipe instead of
//! filling memory), and the consumer waits on the channel with [`Pump::wait`].

use std::io::{self, Read};
use std::sync::mpsc::{Receiver, RecvTimeoutError, sync_channel};
use std::thread::JoinHandle;
use std::time::Duration;

/// Size of one read, and so of one block handed over.
const BLOCK: usize = 64 * 1024;
/// Blocks in flight between the thread and the consumer.
const IN_FLIGHT: usize = 4;
/// Stack of the reader thread: it only copies bytes.
const STACK: usize = 64 * 1024;

/// What [`Pump::wait`] found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Waited {
    /// A block, the end or an error is ready: the next read does not block.
    Ready,
    /// Nothing came in the time given.
    Timeout,
}

pub(crate) struct Pump<R> {
    rx: Receiver<io::Result<Vec<u8>>>,
    /// A message taken off the channel by `wait` and not yet read.
    ahead: Option<io::Result<Vec<u8>>>,
    /// The block being read from, and how far.
    block: Vec<u8>,
    pos: usize,
    thread: Option<JoinHandle<R>>,
}

impl<R: Read + Send + 'static> Pump<R> {
    /// Starts reading `source` on a thread.
    pub(crate) fn start(source: R) -> io::Result<Pump<R>> {
        let (tx, rx) = sync_channel(IN_FLIGHT);
        let thread = std::thread::Builder::new()
            .name("file-log-reader".to_string())
            .stack_size(STACK)
            .spawn(move || {
                let mut source = source;
                loop {
                    let mut block = vec![0u8; BLOCK];
                    match source.read(&mut block) {
                        Ok(0) => break,
                        Ok(n) => {
                            block.truncate(n);
                            if tx.send(Ok(block)).is_err() {
                                break; // the consumer is gone
                            }
                        }
                        Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                        Err(e) => {
                            let _ = tx.send(Err(e));
                            break;
                        }
                    }
                }
                source
            })?;
        Ok(Pump {
            rx,
            ahead: None,
            block: Vec::new(),
            pos: 0,
            thread: Some(thread),
        })
    }

    /// Waits up to `timeout` for the next read to have something to return.
    pub(crate) fn wait(&mut self, timeout: Duration) -> Waited {
        if self.pos < self.block.len() || self.ahead.is_some() {
            return Waited::Ready;
        }
        match self.rx.recv_timeout(timeout) {
            Ok(message) => {
                self.ahead = Some(message);
                Waited::Ready
            }
            Err(RecvTimeoutError::Timeout) => Waited::Timeout,
            // The thread ended: the next read gives the end.
            Err(RecvTimeoutError::Disconnected) => Waited::Ready,
        }
    }

    /// Stops the thread and gives the source back. The thread may be inside a read of `source`:
    /// the caller first makes that read end (for `git`, by killing it).
    pub(crate) fn finish(mut self) -> io::Result<R> {
        let thread = self.thread.take().expect("finished once");
        drop(self.rx);
        thread
            .join()
            .map_err(|_| io::Error::other("the reader thread failed"))
    }
}

impl<R> Read for Pump<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.pos == self.block.len() {
            let message = match self.ahead.take() {
                Some(message) => message,
                None => match self.rx.recv() {
                    Ok(message) => message,
                    Err(_) => return Ok(0), // the thread ended: the end of the output
                },
            };
            self.block = message?;
            self.pos = 0;
        }
        let n = buf.len().min(self.block.len() - self.pos);
        buf[..n].copy_from_slice(&self.block[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    /// Gives `first`, then waits `pause`, then gives `second`, then ends.
    struct Slow {
        step: u8,
        pause: Duration,
    }
    impl Read for Slow {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.step += 1;
            match self.step {
                1 => {
                    buf[..5].copy_from_slice(b"first");
                    Ok(5)
                }
                2 => {
                    std::thread::sleep(self.pause);
                    buf[..6].copy_from_slice(b"second");
                    Ok(6)
                }
                _ => Ok(0),
            }
        }
    }

    fn slow(ms: u64) -> Pump<Slow> {
        Pump::start(Slow {
            step: 0,
            pause: Duration::from_millis(ms),
        })
        .unwrap()
    }

    #[test]
    fn it_gives_the_bytes_in_order_and_then_the_end() {
        let mut pump = slow(1);
        let mut all = Vec::new();
        pump.read_to_end(&mut all).unwrap();
        assert_eq!(all, b"firstsecond");
        assert!(pump.finish().is_ok());
    }

    /// Gives `first`, then waits for the test's word, then gives `second`, then ends.
    struct Held {
        step: u8,
        go: std::sync::mpsc::Receiver<()>,
    }
    impl Read for Held {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.step += 1;
            match self.step {
                1 => {
                    buf[..5].copy_from_slice(b"first");
                    Ok(5)
                }
                2 => {
                    // A safety net: a wait that never times out gets its bytes in the end, and
                    // the test fails on its answer, not by hanging.
                    let _ = self.go.recv_timeout(Duration::from_secs(60));
                    buf[..6].copy_from_slice(b"second");
                    Ok(6)
                }
                _ => Ok(0),
            }
        }
    }

    #[test]
    fn a_short_wait_for_a_quiet_source_times_out_and_does_not_lose_anything() {
        // The source stays quiet until the test says so, so no stall of the machine can let
        // the second part in before the short wait has ended.
        let (release, go) = std::sync::mpsc::channel();
        let mut pump = Pump::start(Held { step: 0, go }).unwrap();
        assert_eq!(pump.wait(Duration::from_secs(60)), Waited::Ready);
        let mut first = [0u8; 5];
        pump.read_exact(&mut first).unwrap();
        assert_eq!(&first, b"first");
        let t = Instant::now();
        assert_eq!(pump.wait(Duration::from_millis(30)), Waited::Timeout);
        // The wait keeps to its own time: far above what load adds to 30 ms.
        assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
        // What comes later is still there.
        release.send(()).unwrap();
        let mut rest = Vec::new();
        pump.read_to_end(&mut rest).unwrap();
        assert_eq!(rest, b"second");
    }

    #[test]
    fn a_wait_returns_at_once_when_a_block_is_ready_or_the_source_has_ended() {
        let mut pump = slow(1);
        std::thread::sleep(Duration::from_millis(100));
        let t = Instant::now();
        assert_eq!(pump.wait(Duration::from_secs(5)), Waited::Ready);
        assert!(t.elapsed() < Duration::from_secs(1));
        let mut all = Vec::new();
        pump.read_to_end(&mut all).unwrap();
        assert_eq!(
            pump.wait(Duration::from_secs(5)),
            Waited::Ready,
            "at the end"
        );
    }

    #[test]
    fn an_error_of_the_source_is_given_by_the_next_read() {
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::other("broken pipe of a test"))
            }
        }
        let mut pump = Pump::start(Broken).unwrap();
        assert_eq!(pump.wait(Duration::from_secs(5)), Waited::Ready);
        let mut b = [0u8; 4];
        assert!(pump.read(&mut b).is_err());
    }

    #[test]
    fn finishing_with_a_block_nobody_read_does_not_hang() {
        struct Endless;
        impl Read for Endless {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                buf.fill(b'x');
                Ok(buf.len())
            }
        }
        let pump = Pump::start(Endless).unwrap();
        std::thread::sleep(Duration::from_millis(50)); // the channel is full, the thread waits
        assert!(pump.finish().is_ok());
    }
}
