//! Minimal `diff`-style CLI: prints a unified diff of two files.
//!
//! Usage: diff [-c N] <old-file> <new-file>
//!   -c N   lines of surrounding context (default 3)

use std::process::exit;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut context = 3usize;
    let mut files: Vec<String> = Vec::new();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-c" | "--context" => {
                i += 1;
                match args.get(i).and_then(|s| s.parse::<usize>().ok()) {
                    Some(n) => context = n,
                    None => fail("-c needs a non-negative number"),
                }
            }
            "-h" | "--help" => {
                println!("usage: diff [-c N] <old-file> <new-file>");
                return;
            }
            other => files.push(other.to_string()),
        }
        i += 1;
    }

    if files.len() != 2 {
        fail("expected exactly two file paths");
    }

    let old = read(&files[0]);
    let new = read(&files[1]);

    match myers_diff::unified_diff(&old, &new, &files[0], &files[1], context) {
        // Mirror GNU diff: exit 1 means "files differ", which scripts rely on.
        Some(d) => {
            print!("{}", d);
            exit(1);
        }
        None => exit(0),
    }
}

fn read(path: &str) -> String {
    match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => fail(&format!("cannot read {}: {}", path, e)),
    }
}

fn fail(msg: &str) -> ! {
    eprintln!("diff: {}", msg);
    exit(2);
}
