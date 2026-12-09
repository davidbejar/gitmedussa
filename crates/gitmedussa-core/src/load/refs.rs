//! The refs of a repository, from `git for-each-ref`, and the detached `HEAD`.

use crate::error::Error;
use crate::oid::ObjectId;
use crate::refs::{GitRef, RefKind};

/// What `for-each-ref` printed, turned into labels.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ParsedRefs {
    /// The branches, remote-tracking branches and tags that point at a commit.
    pub(crate) refs: Vec<GitRef>,
    /// True when one of the branches is the one HEAD is on.
    pub(crate) head_on_branch: bool,
    /// The commits the log walks from because of these refs: every branch, remote-tracking
    /// branch and tag that points at a commit or at a tag of one, `refs/remotes/<remote>/HEAD`
    /// included (it has no label, but `git log --remotes` walks it).
    pub(crate) tips: Vec<ObjectId>,
    /// False when an entry may name a commit that could not be found (a tag of a tag, as Git
    /// 2.31 lists it): then `tips` may lack a tip the log walks. A tree, a blob and a tag of
    /// either name no commit, so they leave this true.
    pub(crate) complete: bool,
}

/// Parses the output of the ref listing ([`Run::Refs`](crate::git::Run), whose format is
/// [`REFS_FORMAT`](crate::git::REFS_FORMAT)). Fields, separated by NUL (a ref name cannot
/// contain one, nor a newline): the full name, the object type and id, the type and id one level
/// down (for an annotated tag), and `*` when HEAD is on this branch (a space otherwise). Records
/// end with a newline.
///
/// - `refs/heads/x` is a local branch (checked out when HEAD is on it), `refs/remotes/x` a
///   remote-tracking branch, `refs/tags/x` a tag; names are the part after those prefixes.
/// - An annotated tag is peeled one level, to the commit it names. A tag of a tag, of a tree or of
///   a blob has no commit to label and is left out, as is anything else that is not a commit; the
///   result says it is not [`complete`](ParsedRefs::complete) only for a tag of a tag.
/// - `refs/remotes/<remote>/HEAD` (which only repeats another remote branch) is left out.
pub(crate) fn parse_for_each_ref(output: &[u8]) -> Result<ParsedRefs, Error> {
    let command = "git for-each-ref";
    let mut parsed = ParsedRefs {
        refs: Vec::new(),
        head_on_branch: false,
        tips: Vec::new(),
        complete: true,
    };
    for line in output.split(|&b| b == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if line.is_empty() {
            continue;
        }
        let mut fields = line.split(|&b| b == 0);
        let (Some(name), Some(kind), Some(id), Some(peeled_kind), Some(peeled), Some(head), None) = (
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
        ) else {
            return Err(Error::malformed_output(
                command,
                "a ref line without its six fields",
            ));
        };
        let name = String::from_utf8_lossy(name);
        let (kind_of_ref, short) = if let Some(short) = name.strip_prefix("refs/heads/") {
            (RefKind::LocalBranch, short)
        } else if let Some(short) = name.strip_prefix("refs/remotes/") {
            (RefKind::RemoteBranch, short)
        } else if let Some(short) = name.strip_prefix("refs/tags/") {
            (RefKind::Tag, short)
        } else {
            continue;
        };
        let target = match (kind, peeled_kind) {
            (b"commit", _) => id,
            (b"tag", b"commit") => peeled,
            // A tree or a blob, or a tag of one, names no commit for the log to walk.
            (b"tree" | b"blob", _) | (b"tag", b"tree" | b"blob") => continue,
            // A tag of a tag (Git 2.31 does not say what it ends at), or anything unknown: a tip
            // the log walks may be missing from the list.
            _ => {
                parsed.complete = false;
                continue;
            }
        };
        let target = ObjectId::from_hex_bytes(target).map_err(|e| Error::object_id(command, e))?;
        parsed.tips.push(target);
        if kind_of_ref == RefKind::RemoteBranch && is_remote_head(short) {
            continue;
        }
        let is_checked_out = kind_of_ref == RefKind::LocalBranch && head.first() == Some(&b'*');
        parsed.head_on_branch |= is_checked_out;
        parsed.refs.push(GitRef {
            kind: kind_of_ref,
            name: short.to_string(),
            target,
            is_checked_out,
        });
    }
    Ok(parsed)
}

/// `origin/HEAD`: the remote's own pointer to its default branch.
fn is_remote_head(short: &str) -> bool {
    short.matches('/').count() == 1 && short.ends_with("/HEAD")
}

/// Parses the output of `git rev-parse --verify --quiet HEAD`: a detached `HEAD` as a label.
pub(crate) fn parse_head(output: &[u8]) -> Result<Option<GitRef>, Error> {
    let text = output.trim_ascii();
    if text.is_empty() {
        return Ok(None);
    }
    let target =
        ObjectId::from_hex_bytes(text).map_err(|e| Error::object_id("git rev-parse", e))?;
    Ok(Some(GitRef {
        kind: RefKind::Head,
        name: "HEAD".to_string(),
        target,
        is_checked_out: false,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::refs::RefKind;

    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const C: &str = "cccccccccccccccccccccccccccccccccccccccc";

    fn oid(hex: &str) -> ObjectId {
        ObjectId::from_hex(hex).unwrap()
    }

    fn line(
        name: &str,
        kind: &str,
        id: &str,
        peeled_kind: &str,
        peeled: &str,
        head: &str,
    ) -> String {
        format!("{name}\0{kind}\0{id}\0{peeled_kind}\0{peeled}\0{head}\n")
    }

    fn parse(text: &str) -> ParsedRefs {
        parse_for_each_ref(text.as_bytes()).unwrap()
    }

    #[test]
    fn local_remote_and_tag_refs_get_their_short_names() {
        let text = [
            line("refs/heads/main", "commit", A, "", "", "*"),
            line("refs/heads/feature/x", "commit", B, "", "", " "),
            line("refs/remotes/origin/main", "commit", A, "", "", " "),
            line("refs/tags/v1.0", "commit", C, "", "", " "),
        ]
        .concat();
        let p = parse(&text);
        assert!(p.head_on_branch);
        let got: Vec<_> = p
            .refs
            .iter()
            .map(|r| (r.kind, r.name.as_str(), r.target, r.is_checked_out))
            .collect();
        assert_eq!(
            got,
            [
                (RefKind::LocalBranch, "main", oid(A), true),
                (RefKind::LocalBranch, "feature/x", oid(B), false),
                (RefKind::RemoteBranch, "origin/main", oid(A), false),
                (RefKind::Tag, "v1.0", oid(C), false),
            ]
        );
    }

    #[test]
    fn an_annotated_tag_is_peeled_to_its_commit() {
        let text = line("refs/tags/v2", "tag", C, "commit", A, " ");
        let p = parse(&text);
        assert_eq!(p.refs.len(), 1);
        assert_eq!(p.refs[0].target, oid(A));
        assert_eq!(p.refs[0].kind, RefKind::Tag);
    }

    #[test]
    fn tags_of_trees_blobs_and_tags_are_left_out_not_an_error() {
        let text = [
            line("refs/tags/tree", "tree", C, "", "", " "),
            line("refs/tags/blob", "blob", C, "", "", " "),
            line("refs/tags/tag-of-tree", "tag", C, "tree", B, " "),
            line("refs/tags/tag-of-tag", "tag", C, "tag", B, " "),
            line("refs/tags/ok", "commit", A, "", "", " "),
        ]
        .concat();
        let p = parse(&text);
        assert_eq!(p.refs.len(), 1);
        assert_eq!(p.refs[0].name, "ok");
    }

    #[test]
    fn only_a_tag_of_a_tag_makes_the_refs_incomplete() {
        let tree = [
            line("refs/tags/tree", "tree", C, "", "", " "),
            line("refs/tags/blob", "blob", C, "", "", " "),
            line("refs/tags/tag-of-tree", "tag", C, "tree", B, " "),
            line("refs/tags/tag-of-blob", "tag", C, "blob", B, " "),
            line("refs/tags/ok", "commit", A, "", "", " "),
        ]
        .concat();
        let p = parse(&tree);
        assert!(
            p.complete,
            "a tree or a blob names no commit the log could walk"
        );
        assert_eq!(p.tips, [oid(A)]);
        let tag = line("refs/tags/tag-of-tag", "tag", C, "tag", B, " ");
        assert!(
            !parse(&tag).complete,
            "what a tag of a tag names is not known"
        );
    }

    #[test]
    fn the_symbolic_head_of_a_remote_is_left_out_but_a_branch_named_head_elsewhere_stays() {
        let text = [
            line("refs/remotes/origin/HEAD", "commit", A, "", "", " "),
            line("refs/remotes/origin/main", "commit", A, "", "", " "),
            line("refs/heads/HEAD", "commit", B, "", "", " "),
        ]
        .concat();
        let names: Vec<_> = parse(&text).refs.into_iter().map(|r| r.name).collect();
        assert_eq!(names, ["origin/main", "HEAD"]);
    }

    #[test]
    fn no_branch_checked_out_means_head_is_not_on_a_branch() {
        let p = parse(&line("refs/heads/main", "commit", A, "", "", " "));
        assert!(!p.head_on_branch);
        assert!(!p.refs[0].is_checked_out);
        assert_eq!(parse("").refs.len(), 0);
    }

    #[test]
    fn other_namespaces_and_blank_lines_are_ignored() {
        let text = format!(
            "\n{}{}",
            line("refs/stash", "commit", A, "", "", " "),
            line("refs/notes/commits", "commit", B, "", "", " ")
        );
        assert!(parse(&text).refs.is_empty());
    }

    #[test]
    fn a_ref_name_that_is_not_utf8_is_converted() {
        let mut bytes = b"refs/heads/caf\xe9\0commit\0".to_vec();
        bytes.extend_from_slice(A.as_bytes());
        bytes.extend_from_slice(b"\0\0\0 \n");
        let p = parse_for_each_ref(&bytes).unwrap();
        assert_eq!(p.refs[0].name, "caf\u{fffd}");
    }

    #[test]
    fn a_line_with_the_wrong_number_of_fields_is_unreadable_output() {
        for text in [
            "refs/heads/main\0commit\n",
            "garbage\n",
            "a\0b\0c\0d\0e\0f\0g\n",
        ] {
            let e = parse_for_each_ref(text.as_bytes()).unwrap_err();
            assert!(
                matches!(e, Error::MalformedOutput { .. }),
                "{text:?}: {e:?}"
            );
        }
    }

    #[test]
    fn a_bad_object_id_is_unreadable_output_and_a_sha256_id_unsupported() {
        let e = parse_for_each_ref(line("refs/heads/m", "commit", "zz", "", "", " ").as_bytes())
            .unwrap_err();
        assert!(matches!(e, Error::MalformedOutput { .. }), "{e:?}");
        let long = "a".repeat(64);
        let e = parse_for_each_ref(line("refs/heads/m", "commit", &long, "", "", " ").as_bytes())
            .unwrap_err();
        assert_eq!(
            e,
            Error::UnsupportedRepository(crate::error::UnsupportedReason::Sha256)
        );
    }

    #[test]
    fn a_crlf_line_ending_is_tolerated() {
        let text = line("refs/heads/main", "commit", A, "", "", "*").replace('\n', "\r\n");
        // The last field is the HEAD flag; a trailing CR must not hide the star.
        assert!(parse(&text).head_on_branch);
    }

    #[test]
    fn a_detached_head_is_a_head_label() {
        let r = parse_head(format!("{A}\n").as_bytes()).unwrap().unwrap();
        assert_eq!(
            (r.kind, r.name.as_str(), r.target, r.is_checked_out),
            (RefKind::Head, "HEAD", oid(A), false)
        );
    }

    #[test]
    fn no_head_output_means_no_label_and_garbage_is_an_error() {
        assert_eq!(parse_head(b"").unwrap(), None);
        assert_eq!(parse_head(b"\n").unwrap(), None);
        assert!(matches!(
            parse_head(b"not an id\n").unwrap_err(),
            Error::MalformedOutput { .. }
        ));
    }

    #[test]
    fn the_format_has_the_fields_the_parser_reads() {
        assert_eq!(crate::git::REFS_FORMAT.matches("%00").count(), 5);
    }
}
