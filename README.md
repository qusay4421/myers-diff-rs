# myers-diff-rs

A from-scratch implementation of Myers' O(ND) diff algorithm in Rust, with a
unified-diff formatter and a small `diff`-style CLI on top of it.

This is the same algorithm that backs `git diff`, GNU `diff -u`, and most code
review tools. The point of the project was to implement the real thing (greedy
edit-graph search with backtracking), not a quadratic dynamic-programming
shortcut, and to prove it correct against brute-force oracles.

## What it does

- `diff(old, new)` computes a shortest edit script between two slices of any
  `PartialEq` type (lines, bytes, chars, tokens). Each op is `Equal`, `Delete`,
  or `Insert` and carries indices back into the input.
- `unified_diff(...)` is a line-oriented formatter that groups edits into hunks
  with configurable context and emits `@@ -a,b +c,d @@` headers. Output matches
  GNU `diff -u` byte for byte on the cases I tested.
- `apply(old, new, ops)` replays a script to reconstruct `new`, which doubles as
  a correctness oracle.
- The `diff` binary diffs two files and returns exit code 1 when they differ,
  the same convention scripts expect from GNU diff.

## How it works (the interesting bit)

Myers models the problem as a walk through an edit graph where moving right is a
deletion, down is an insertion, and a diagonal is a matched element (free). The
shortest edit script is the shortest path to the bottom-right corner.

Instead of filling an O(n·m) table, the algorithm searches by edit distance `d`.
For each `d` it tracks one number per diagonal `k`: the furthest `x` reachable
using exactly `d` edits, stored in a `V` array indexed by `k`. Each round extends
every diagonal by one edit, then "snakes" down any run of equal elements for
free. The first round that reaches the corner gives the edit distance, and the
saved `V` snapshots are replayed backward to recover the actual script.

That makes it O((n+m)·D) time, where D is the edit distance. When two files are
similar (small D), this is dramatically cheaper than the O(n·m) table, which is
exactly the case that matters for source diffs.

## Run it

```
cargo build --release
./target/release/diff old.txt new.txt          # 3 lines of context (default)
./target/release/diff -c 1 old.txt new.txt     # 1 line of context
```

Use as a library:

```rust
use myers_diff::{diff, Op};

let a: Vec<char> = "kitten".chars().collect();
let b: Vec<char> = "sitting".chars().collect();
for op in diff(&a, &b) {
    match op {
        Op::Equal { old, .. } => print!("{}", a[old]),
        Op::Delete { old }    => print!("[-{}]", a[old]),
        Op::Insert { new }    => print!("[+{}]", b[new]),
    }
}
```

## Test it

```
cargo test --release
cargo clippy --all-targets -- -D warnings
```

The suite (12 tests) checks the paper's `ABCABBA -> CBABAC` example, pure
insert/delete, and unified-diff hunk shaping and splitting. The core is a
randomized differential test over 3000 random string pairs with three oracles on
every case:

1. `apply(a, diff(a, b)) == b` (the script is valid).
2. `edit_distance == len(a) + len(b) - 2 * LCS(a, b)`, with LCS computed by an
   independent brute-force DP table (the script is genuinely shortest).
3. Every `Equal` op points at positions that really are equal on both sides.

## Notes / next steps

- The greedy variant uses O((n+m)·D) memory for the trace. The linear-space
  refinement from the same paper (recursive middle-snake) would cut that to
  O(n+m); the current version is the clearer starting point.
- A `--color` mode and word-level diffing would make the CLI more practical.

## License

MIT
