//! `gitmedussa-testrepo <folder> [options]`: writes a synthetic Git repository and prints a
//! summary.

use std::path::PathBuf;
use std::process::ExitCode;

use gitmedussa_testrepo::{disk_bytes, generate, DiffFixtures, LongFile, Options};

const USAGE: &str = "usage: gitmedussa-testrepo <folder> [--commits N] [--branches N] [--tags N] [--seed N] [--no-commit-graph] [--no-long-file] [--diff-fixtures] [--git PATH]
With no option the folder gets the synthetic-100k dataset: 100000 commits, 400 branches, 40 tags,
seed 1, commit-graph written. The folder must be missing or empty.
--no-long-file leaves out the long file that the dataset has for the blame benchmark: one text file of
about 5000 lines that about one trunk commit in five changes, moved to another folder once.
--diff-fixtures adds two commits on top of main with large files, for the diff benchmark.";

fn parse() -> Result<(PathBuf, Options), String> {
    let mut args = std::env::args().skip(1);
    let mut dir = None;
    // The dataset has the long file; the library's default does not (see `Options::long_file`).
    let mut o = Options {
        long_file: Some(LongFile::default()),
        ..Options::default()
    };
    fn num<T: std::str::FromStr>(v: Option<String>, flag: &str) -> Result<T, String> {
        v.ok_or(format!("{flag} needs a value"))?
            .parse()
            .map_err(|_| format!("{flag} needs a number"))
    }
    while let Some(a) = args.next() {
        match a.as_str() {
            "--commits" => o.commits = num(args.next(), &a)?,
            "--branches" => o.branches = num(args.next(), &a)?,
            "--tags" => o.tags = num(args.next(), &a)?,
            "--seed" => o.seed = num(args.next(), &a)?,
            "--no-commit-graph" => o.commit_graph = false,
            "--no-long-file" => o.long_file = None,
            "--diff-fixtures" => o.diff_fixtures = Some(DiffFixtures::default()),
            "--git" => o.git = args.next().ok_or("--git needs a value")?.into(),
            "-h" | "--help" => return Err(String::new()),
            _ if a.starts_with("--") => return Err(format!("unknown option {a}")),
            _ if dir.is_none() => dir = Some(PathBuf::from(a)),
            _ => return Err("only one folder is accepted".into()),
        }
    }
    Ok((dir.ok_or("a folder is required")?, o))
}

fn main() -> ExitCode {
    let (dir, options) = match parse() {
        Ok(v) => v,
        Err(m) => {
            if !m.is_empty() {
                eprintln!("gitmedussa-testrepo: {m}");
            }
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match generate(&dir, &options) {
        Ok(s) => {
            println!("folder: {}", dir.display());
            println!("seed: {}", options.seed);
            println!("commits: {}", s.commits);
            println!("merges: {}", s.merges);
            println!("octopus_merges: {}", s.octopus_merges);
            println!("branches: {}", s.branches);
            println!("unmerged_branches: {}", s.unmerged_branches);
            println!("remote_branches: {}", s.remote_branches);
            println!("tags: {}", s.tags);
            println!("annotated_tags: {}", s.annotated_tags);
            println!("authors: {}", s.authors);
            println!("commit_graph: {}", s.commit_graph);
            println!("head: {}", s.head);
            println!("diff_fixtures: {}", s.fixtures.is_some());
            match &s.long_file {
                Some(l) => {
                    println!("long_file: {}", l.path);
                    println!(
                        "long_file_old_path: {}",
                        l.old_path.as_deref().unwrap_or("-")
                    );
                    println!("long_file_lines: {}", l.lines);
                    println!("long_file_commits: {}", l.commits);
                }
                None => println!("long_file: none"),
            }
            println!("history_seconds: {:.2}", s.history_time.as_secs_f64());
            if let Some(t) = s.commit_graph_time {
                println!("commit_graph_seconds: {:.2}", t.as_secs_f64());
            }
            if let Ok(b) = disk_bytes(&dir) {
                println!("disk_bytes: {b}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("gitmedussa-testrepo: {e}");
            ExitCode::from(1)
        }
    }
}
