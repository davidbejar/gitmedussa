use super::*;

const C1: &str = "dfe4c0bf46ebbecb2c54974666c5945b6140a152";
const C2: &str = "4aa0960260f08a4aaa2f48664cbdfa3d604ff33f";
const C3: &str = "5743a34358493b9dd35f0e37f9a93d015c31f500";
const ZERO: &str = "0000000000000000000000000000000000000000";

fn id(hex: &str) -> ObjectId {
    ObjectId::from_hex(hex).unwrap()
}

/// What `git blame --incremental HEAD -- b.txt` printed for a file renamed from `a.txt`.
fn sample() -> String {
    let meta = |summary: &str| {
        format!(
            "author Ann\nauthor-mail <ann@x.org>\nauthor-time 1797000399\nauthor-tz +0700\n\
             committer Bob\ncommitter-mail <bob@x.org>\ncommitter-time 1797000399\n\
             committer-tz +0700\nsummary {summary}\n"
        )
    };
    format!(
        "{C1} 1 1 1\n{}previous {C2} b.txt\nfilename b.txt\n\
         {C1} 3 3 1\nprevious {C2} b.txt\nfilename b.txt\n\
         {C2} 4 5 1\n{}previous {C3} a.txt\nfilename b.txt\n\
         {C3} 1 2 1\n{}boundary\nfilename a.txt\n\
         {C3} 3 4 1\nfilename a.txt\n",
        meta("change"),
        meta("rename and add"),
        meta("first"),
    )
}

fn parse_in_chunks(chunks: &[&[u8]]) -> Result<BlameBatch> {
    let mut parser = IncrementalParser::new();
    let mut all = BlameBatch::default();
    for chunk in chunks {
        let mut batch = BlameBatch::default();
        parser.feed(chunk, &mut batch)?;
        all.authors.extend(batch.authors);
        all.commits.extend(batch.commits);
        all.files.extend(batch.files);
        all.origins.extend(batch.origins);
        all.entries.extend(batch.entries);
    }
    parser.finish()?;
    Ok(all)
}

fn parse(text: &[u8]) -> Result<BlameBatch> {
    parse_in_chunks(&[text])
}

#[test]
fn a_real_output_is_read_into_tables_and_entries() {
    let batch = parse(sample().as_bytes()).unwrap();
    assert_eq!(batch.authors.len(), 1);
    assert_eq!(&*batch.authors[0].name, "Ann");
    assert_eq!(&*batch.authors[0].mail, "ann@x.org");
    let ids: Vec<ObjectId> = batch.commits.iter().map(|c| c.id).collect();
    assert_eq!(ids, [id(C1), id(C2), id(C3)]);
    assert_eq!(batch.commits[0].time, 1_797_000_399);
    assert_eq!(batch.commits[0].tz_minutes, 7 * 60);
    assert_eq!(&*batch.commits[0].summary, "change");
    assert_eq!(&*batch.commits[1].summary, "rename and add");
    assert!(!batch.commits[0].boundary && !batch.commits[1].boundary);
    assert!(batch.commits[2].boundary, "the root commit is a boundary");
    let files: Vec<&[u8]> = batch.files.iter().map(|f| &**f).collect();
    assert_eq!(files, [b"b.txt".as_slice(), b"a.txt".as_slice()]);
    // The two entries of the same origin share it; the last has no `previous`.
    assert_eq!(batch.origins.len(), 3);
    assert_eq!(
        batch.origins[1],
        Origin {
            attribution: Attribution::Commit(1),
            file: 0,
            previous: Some(Previous {
                commit: id(C3),
                file: 1
            })
        }
    );
    assert_eq!(batch.origins[2].previous, None);
    assert_eq!(batch.origins[2].file, 1, "the name the file had then");
    let entries: Vec<(u32, u32, u32, u32)> = batch
        .entries
        .iter()
        .map(|e| (e.origin, e.source_start, e.result_start, e.count))
        .collect();
    assert_eq!(
        entries,
        [
            (0, 0, 0, 1),
            (0, 2, 2, 1),
            (1, 3, 4, 1),
            (2, 0, 1, 1),
            (2, 2, 3, 1)
        ]
    );
}

#[test]
fn the_result_is_the_same_cut_at_every_byte_offset() {
    let text = sample().into_bytes();
    let whole = parse(&text).unwrap();
    for cut in 0..=text.len() {
        let (a, b) = text.split_at(cut);
        assert_eq!(parse_in_chunks(&[a, b]).unwrap(), whole, "cut at {cut}");
    }
    let bytes: Vec<&[u8]> = text.chunks(1).collect();
    assert_eq!(
        parse_in_chunks(&bytes).unwrap(),
        whole,
        "one byte at a time"
    );
}

#[test]
fn a_batch_holds_only_what_is_new() {
    let text = sample();
    let mut parser = IncrementalParser::new();
    let mut first = BlameBatch::default();
    // Up to the end of the first entry.
    let split = text.find(&format!("{C1} 3 3 1")).unwrap();
    parser.feed(&text.as_bytes()[..split], &mut first).unwrap();
    assert_eq!(first.entries.len(), 1);
    assert_eq!(first.commits.len(), 1);
    let mut second = BlameBatch::default();
    parser.feed(&text.as_bytes()[split..], &mut second).unwrap();
    assert_eq!(second.entries.len(), 4);
    assert_eq!(
        second.commits.len(),
        2,
        "the first commit is not sent again"
    );
    assert!(second.authors.is_empty(), "nor its author");
    assert_eq!(second.files.len(), 1, "only a.txt is new");
    parser.finish().unwrap();
}

#[test]
fn keys_it_does_not_know_are_skipped() {
    let text = format!(
        "{C1} 1 1 1\nauthor Ann\nfrobnicate 42\nauthor-mail <a@b>\nignored\nunblamable\n\
         author-time 5\nauthor-tz -0130\nsummary s\nfilename f\n"
    );
    let batch = parse(text.as_bytes()).unwrap();
    assert_eq!(batch.entries.len(), 1);
    assert_eq!(batch.commits[0].tz_minutes, -90);
    assert_eq!(&*batch.commits[0].summary, "s");
}

#[test]
fn a_line_not_committed_yet_is_not_a_commit() {
    let text = format!(
        "{ZERO} 6 6 2\nauthor Not Committed Yet\nauthor-mail <not.committed.yet>\n\
         author-time 5\nauthor-tz +0000\nsummary Version of b.txt from b.txt\n\
         previous {C1} b.txt\nfilename b.txt\n"
    );
    let batch = parse(text.as_bytes()).unwrap();
    assert!(batch.commits.is_empty(), "no fake commit");
    assert!(batch.authors.is_empty(), "no fake author");
    assert_eq!(batch.origins[0].attribution, Attribution::NotCommitted);
    assert_eq!(
        batch.origins[0].previous.map(|p| p.commit),
        Some(id(C1)),
        "the previous version is kept"
    );
    assert_eq!(batch.entries[0].count, 2);
}

#[test]
fn quoted_names_are_unquoted_to_bytes() {
    let text = format!(
        "{C1} 1 1 1\nsummary s\nfilename \"a\\nb\\t\\\"q\\\"\\\\\"\n\
         {C1} 2 2 1\nfilename \"\\303\\251.txt\"\n\
         {C1} 3 3 1\nfilename -x\n\
         {C1} 4 4 1\nfilename with space.txt\n"
    );
    let batch = parse(text.as_bytes()).unwrap();
    let files: Vec<&[u8]> = batch.files.iter().map(|f| &**f).collect();
    assert_eq!(
        files,
        [
            b"a\nb\t\"q\"\\".as_slice(),
            "\u{e9}.txt".as_bytes(),
            b"-x",
            b"with space.txt"
        ]
    );
}

#[test]
fn unquote_follows_gits_escapes() {
    assert_eq!(unquote(b"plain"), Some(b"plain".to_vec()));
    assert_eq!(unquote(b"\"\""), Some(Vec::new()));
    assert_eq!(
        unquote(b"\"\\a\\b\\f\\n\\r\\t\\v\""),
        Some(b"\x07\x08\x0c\n\r\t\x0b".to_vec())
    );
    assert_eq!(unquote(b"\"\\001\\177\\377\""), Some(vec![1, 0x7f, 0xff]));
    for bad in [
        b"\"abc".as_slice(),
        b"\"",
        b"\"a\"b\"",
        b"\"\\q\"",
        b"\"\\400\"",
        b"\"\\\"",
        b"\"\\0\"",
        b"\"\\08\"",
    ] {
        assert_eq!(unquote(bad), None, "{}", String::from_utf8_lossy(bad));
    }
}

#[test]
fn names_that_are_not_utf8_stay_bytes_and_authors_are_replaced() {
    let mut text = Vec::new();
    text.extend_from_slice(format!("{C1} 1 1 1\nauthor Fr").as_bytes());
    text.push(0xe9);
    text.extend_from_slice(b"d\nauthor-mail <m\xffx>\nsummary s\xfe\nfilename f\xff.txt\n");
    let batch = parse(&text).unwrap();
    assert_eq!(&*batch.authors[0].name, "Fr\u{fffd}d");
    assert_eq!(&*batch.authors[0].mail, "m\u{fffd}x");
    assert_eq!(&*batch.commits[0].summary, "s\u{fffd}");
    assert_eq!(&*batch.files[0], b"f\xff.txt");
}

#[test]
fn long_author_and_summary_are_cut_at_a_character() {
    let long = "\u{e9}".repeat(MAX_SUMMARY_BYTES);
    let text = format!("{C1} 1 1 1\nauthor {long}\nsummary {long}\nfilename f\n");
    let batch = parse(text.as_bytes()).unwrap();
    assert!(batch.authors[0].name.len() <= MAX_AUTHOR_BYTES);
    assert!(batch.commits[0].summary.len() <= MAX_SUMMARY_BYTES);
    assert!(!batch.authors[0].name.is_empty());
}

#[test]
fn a_huge_line_count_is_the_models_to_refuse() {
    // `1 + 4294967294` still fits in a u32: the parser has no length to compare it with.
    let text = format!("{C1} 1 1 4294967294\nfilename f\n");
    let batch = parse(text.as_bytes()).unwrap();
    assert_eq!(batch.entries[0].count, 4_294_967_294);
}

/// Each of these is refused with an error, wherever the input ends.
fn malformed() -> Vec<(&'static str, Vec<u8>)> {
    // A header and then the `filename` line that would end the entry: what is refused is the
    // header, not an entry left open.
    let h = |rest: &str| format!("{C1} {rest}\nfilename f\n").into_bytes();
    let hn = |rest: &str| format!("{C1} {rest}\n").into_bytes();
    let mut table: Vec<(&'static str, Vec<u8>)> = vec![
        ("a header and nothing else", hn("1 1 1")),
        (
            "an entry that never ends",
            format!("{C1} 1 1 1\nauthor A\nsummary s\n").into_bytes(),
        ),
        (
            "a header in the middle of an entry",
            format!("{C1} 1 1 1\nauthor A\n{C2} 1 2 1\nfilename f\n").into_bytes(),
        ),
        (
            "an unfinished last line",
            format!("{C1} 1 1 1\nfilename f").into_bytes(),
        ),
        ("no source line", h("0 1 1")),
        ("no result line", h("1 0 1")),
        ("no lines", h("1 1 0")),
        ("a count that is not a number", h("1 1 x")),
        ("a negative count", h("1 1 -1")),
        ("a count beyond 32 bits", h("1 1 99999999999")),
        ("a source range that overflows", h("4294967295 1 2")),
        ("a result range that overflows", h("1 4294967295 2")),
        ("too few fields", h("1 1")),
        ("too many fields", h("1 1 1 1")),
        ("a double space", h("1  1 1")),
        (
            "an id that is not hex",
            format!("{} 1 1 1\nfilename f\n", "g".repeat(40)).into_bytes(),
        ),
        ("a short id", b"abc 1 1 1\nfilename f\n".to_vec()),
        (
            "a 64 digit id",
            format!("{} 1 1 1\nfilename f\n", "a".repeat(64)).into_bytes(),
        ),
        ("a blank line", b"\n".to_vec()),
        ("text that is no header", b"hello\n".to_vec()),
        (
            "a bad time",
            format!("{C1} 1 1 1\nauthor-time soon\nfilename f\n").into_bytes(),
        ),
        (
            "a bad zone",
            format!("{C1} 1 1 1\nauthor-tz +07\nfilename f\n").into_bytes(),
        ),
        (
            "a zone of a day or more",
            format!("{C1} 1 1 1\nauthor-tz +2400\nfilename f\n").into_bytes(),
        ),
        (
            "a previous with a bad id",
            format!("{C1} 1 1 1\nprevious nope f\nfilename f\n").into_bytes(),
        ),
        (
            "a previous with no name",
            format!("{C1} 1 1 1\nprevious {C2}\nfilename f\n").into_bytes(),
        ),
        (
            "a name with a quote that does not end",
            format!("{C1} 1 1 1\nfilename \"abc\n").into_bytes(),
        ),
        (
            "a name with an escape that does not exist",
            format!("{C1} 1 1 1\nfilename \"a\\qb\"\n").into_bytes(),
        ),
        (
            "an empty name",
            format!("{C1} 1 1 1\nfilename \n").into_bytes(),
        ),
        ("no name", format!("{C1} 1 1 1\nfilename\n").into_bytes()),
    ];
    // A line longer than any name, with no end.
    table.push(("a line that never ends", vec![b'a'; MAX_LINE_BYTES + 1]));
    table
}

#[test]
fn malformed_output_is_an_error_and_never_a_panic() {
    for (what, bytes) in malformed() {
        assert!(parse(&bytes).is_err(), "{what} was accepted");
        // And cut at any place, in two chunks: an error or not, but no panic.
        for cut in (0..=bytes.len()).step_by(7) {
            let (a, b) = bytes.split_at(cut);
            let _ = parse_in_chunks(&[a, b]);
        }
    }
}

#[test]
fn truncated_real_output_is_an_error_at_every_cut_inside_an_entry() {
    let text = sample().into_bytes();
    let whole_entry_ends: Vec<usize> = text
        .windows(1)
        .enumerate()
        .filter(|(i, _)| {
            // An entry ends after a `filename` line.
            let head = &text[..*i + 1];
            head.ends_with(b"\n")
                && head[..head.len() - 1]
                    .rsplit(|b| *b == b'\n')
                    .next()
                    .is_some_and(|line| line.starts_with(b"filename "))
        })
        .map(|(i, _)| i + 1)
        .collect();
    assert_eq!(whole_entry_ends.len(), 5);
    for cut in 1..text.len() {
        let result = parse(&text[..cut]);
        let at_a_boundary = whole_entry_ends.contains(&cut);
        assert_eq!(result.is_ok(), at_a_boundary, "cut at {cut}");
    }
}

#[test]
fn garbage_never_panics() {
    // A small xorshift generator: the same bytes on every run.
    let mut state = 0x2545_f491_4f6c_dd1du64;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let alphabet: &[&[u8]] = &[
        b"filename ",
        b"previous ",
        b"author ",
        b"author-time ",
        b"author-tz ",
        b"summary ",
        b"boundary",
        b"\n",
        b" ",
        b"\"",
        b"\\",
        b"0",
        b"1",
        b"99999999999",
        b"+0700",
        b"\xff",
        C1.as_bytes(),
        ZERO.as_bytes(),
    ];
    for _ in 0..3000 {
        let mut bytes = Vec::new();
        for _ in 0..(next() % 40) {
            bytes.extend_from_slice(alphabet[(next() % alphabet.len() as u64) as usize]);
        }
        let _ = parse(&bytes);
    }
}

#[test]
fn an_over_long_subject_or_author_is_cut_and_the_blame_goes_on() {
    // A commit message can hold a subject of any length; Git prints it whole.
    for (key, long) in [
        ("summary", "s".repeat(70_000)),
        ("author", "A".repeat(70_000)),
        ("author-mail", format!("<{}@x.org>", "m".repeat(70_000))),
        ("committer", "C".repeat(70_000)),
        ("committer-mail", format!("<{}@x.org>", "m".repeat(70_000))),
    ] {
        // The other metadata of the entry, without the key that is long.
        let meta = "author Ann\nauthor-mail <ann@x.org>\nauthor-time 1797000399\n\
                    author-tz +0700\nsummary short\n"
            .replace(&format!("{key} "), "#");
        let text = format!("{C1} 1 1 1\n{key} {long}\n{meta}filename f\n{C2} 2 2 1\nfilename f\n");
        let whole = parse(text.as_bytes()).unwrap_or_else(|e| panic!("{key}: {e}"));
        assert_eq!(whole.entries.len(), 2, "{key}");
        // And cut anywhere, in two chunks and in thousands of small ones.
        for cut in [1, 100, 65_535, 65_536, 65_537, 70_000, text.len() - 3] {
            let (a, b) = text.as_bytes().split_at(cut);
            let two = parse_in_chunks(&[a, b]).unwrap_or_else(|e| panic!("{key} at {cut}: {e}"));
            assert_eq!(two.entries, whole.entries, "{key} at {cut}");
            assert_eq!(two.commits, whole.commits, "{key} at {cut}");
        }
        let small: Vec<&[u8]> = text.as_bytes().chunks(997).collect();
        assert_eq!(
            parse_in_chunks(&small).unwrap().entries,
            whole.entries,
            "{key}"
        );
    }
    let long = format!(
        "{C1} 1 1 1\nsummary {}\nauthor Ann\nfilename f\n",
        "s".repeat(70_000)
    );
    let batch = parse(long.as_bytes()).unwrap();
    assert!(batch.commits[0].summary.len() <= MAX_SUMMARY_BYTES);
    assert!(batch.commits[0].summary.starts_with("sss"));
}

#[test]
fn any_other_over_long_line_is_still_an_error() {
    for key in [
        "filename",
        "previous",
        "author-time",
        "boundary",
        "unknown-key",
        "",
    ] {
        let text = format!("{C1} 1 1 1\n{key} {}\nfilename f\n", "x".repeat(70_000));
        assert!(parse(text.as_bytes()).is_err(), "{key}");
    }
    let header = format!("{C1} 1 1 1 {}\n", "1".repeat(70_000));
    assert!(parse(header.as_bytes()).is_err());
}
