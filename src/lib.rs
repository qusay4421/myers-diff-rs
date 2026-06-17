//! Myers' O(ND) diff: the greedy shortest-edit-script algorithm from
//! "An O(ND) Difference Algorithm and Its Variations" (Myers, 1986).
//!
//! The core is generic over any `PartialEq` element, so it diffs lines, bytes,
//! characters, or tokens. `unified_diff` is a line-oriented formatter built on
//! top of it.

/// One operation in an edit script. Indices point back into the original
/// `old`/`new` slices so callers can recover the actual elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    /// `old[old]` equals `new[new]`; kept unchanged.
    Equal { old: usize, new: usize },
    /// `old[old]` was removed.
    Delete { old: usize },
    /// `new[new]` was added.
    Insert { new: usize },
}

/// Compute a shortest edit script turning `old` into `new`.
///
/// Runs in O((n+m)·D) time and O((n+m)·D) space, where D is the edit distance
/// (number of insertions + deletions). When the inputs are similar, D is small
/// and this is far cheaper than the O(nm) dynamic-programming table.
pub fn diff<T: PartialEq>(old: &[T], new: &[T]) -> Vec<Op> {
    let n = old.len();
    let m = new.len();

    // Both empty: nothing to do. Avoids a zero-sized offset below.
    if n == 0 && m == 0 {
        return Vec::new();
    }

    let trace = match build_trace(old, new) {
        Some(t) => t,
        // Reached only if max iterations are exhausted without meeting, which
        // is impossible for finite inputs; kept as a defensive fallback.
        None => return naive_replace(n, m),
    };
    backtrack(&trace, n, m)
}

// A V array is the furthest-reaching x on each diagonal k for one d-round.
// k ranges over [-d, d], stored with `offset = max` added so it indexes a Vec.
fn build_trace<T: PartialEq>(old: &[T], new: &[T]) -> Option<Vec<Vec<isize>>> {
    let n = old.len() as isize;
    let m = new.len() as isize;
    let max = (n + m) as usize;
    let offset = max;

    let mut v = vec![0isize; 2 * max + 1];
    let mut trace: Vec<Vec<isize>> = Vec::new();

    for d in 0..=max as isize {
        // Snapshot V *before* this round mutates it, so backtrack can replay the
        // exact furthest-reaching choices that were made at each depth.
        trace.push(v.clone());

        let mut k = -d;
        while k <= d {
            // Choose the move that reached furthest: down (insertion) vs right
            // (deletion). The boundary cases force the only legal direction.
            let down = k == -d || (k != d && v[(k - 1 + offset as isize) as usize] < v[(k + 1 + offset as isize) as usize]);
            let mut x = if down {
                v[(k + 1 + offset as isize) as usize]
            } else {
                v[(k - 1 + offset as isize) as usize] + 1
            };
            let mut y = x - k;

            // Follow the diagonal of equal elements for free; this snake is what
            // makes the algorithm cheap on similar inputs.
            while x < n && y < m && old[x as usize] == new[y as usize] {
                x += 1;
                y += 1;
            }

            v[(k + offset as isize) as usize] = x;

            if x >= n && y >= m {
                return Some(trace);
            }
            k += 2;
        }
    }
    None
}

// Walk the recorded traces backward from (n, m) to (0, 0), turning each step
// into Equal/Delete/Insert ops. We build the script in reverse, then flip it.
fn backtrack(trace: &[Vec<isize>], n: usize, m: usize) -> Vec<Op> {
    let max = n + m;
    let offset = max as isize;
    let mut x = n as isize;
    let mut y = m as isize;
    let mut ops: Vec<Op> = Vec::new();

    for d in (0..trace.len()).rev() {
        let v = &trace[d];
        let k = x - y;
        let di = d as isize;

        let prev_k = if k == -di || (k != di && v[(k - 1 + offset) as usize] < v[(k + 1 + offset) as usize]) {
            k + 1
        } else {
            k - 1
        };
        let prev_x = v[(prev_k + offset) as usize];
        let prev_y = prev_x - prev_k;

        // Unwind the diagonal snake: each diagonal step is an unchanged element.
        while x > prev_x && y > prev_y {
            ops.push(Op::Equal { old: (x - 1) as usize, new: (y - 1) as usize });
            x -= 1;
            y -= 1;
        }

        // The single non-diagonal step into this round is the actual edit.
        if d > 0 {
            if x == prev_x {
                ops.push(Op::Insert { new: (y - 1) as usize });
            } else {
                ops.push(Op::Delete { old: (x - 1) as usize });
            }
        }

        x = prev_x;
        y = prev_y;
    }

    ops.reverse();
    ops
}

// Fallback only: delete everything then insert everything. Never the shortest
// script, but always valid.
fn naive_replace(n: usize, m: usize) -> Vec<Op> {
    let mut ops = Vec::with_capacity(n + m);
    for old in 0..n {
        ops.push(Op::Delete { old });
    }
    for new in 0..m {
        ops.push(Op::Insert { new });
    }
    ops
}

/// The number of insertions plus deletions in a script (the Levenshtein-style
/// edit distance without substitutions).
pub fn edit_distance(ops: &[Op]) -> usize {
    ops.iter()
        .filter(|o| !matches!(o, Op::Equal { .. }))
        .count()
}

/// Render a line-oriented unified diff. `context` is how many unchanged lines to
/// keep around each change. Returns `None` when the inputs are identical.
pub fn unified_diff(
    old: &str,
    new: &str,
    old_name: &str,
    new_name: &str,
    context: usize,
) -> Option<String> {
    let old_lines: Vec<&str> = split_lines(old);
    let new_lines: Vec<&str> = split_lines(new);
    let ops = diff(&old_lines, &new_lines);

    if edit_distance(&ops) == 0 {
        return None;
    }

    let hunks = group_into_hunks(&ops, context);
    if hunks.is_empty() {
        return None;
    }

    let mut out = String::new();
    out.push_str(&format!("--- {}\n", old_name));
    out.push_str(&format!("+++ {}\n", new_name));

    for hunk in &hunks {
        let (os, ol, ns, nl) = hunk_ranges(hunk);
        // Unified-diff line numbers are 1-based; a zero-length range starts at
        // the line *before* the gap, which is the standard convention.
        let ostart = if ol == 0 { os } else { os + 1 };
        let nstart = if nl == 0 { ns } else { ns + 1 };
        out.push_str(&format!("@@ -{},{} +{},{} @@\n", ostart, ol, nstart, nl));
        for op in hunk {
            match op {
                Op::Equal { old, .. } => out.push_str(&format!(" {}\n", old_lines[*old])),
                Op::Delete { old } => out.push_str(&format!("-{}\n", old_lines[*old])),
                Op::Insert { new } => out.push_str(&format!("+{}\n", new_lines[*new])),
            }
        }
    }
    Some(out)
}

// Treat a trailing newline as a terminator, not as a final empty line, so
// "a\nb\n" is two lines. Matches how diff tools count lines.
fn split_lines(s: &str) -> Vec<&str> {
    if s.is_empty() {
        return Vec::new();
    }
    let mut lines: Vec<&str> = s.split('\n').collect();
    if s.ends_with('\n') {
        lines.pop();
    }
    lines
}

// Slice the flat op list into hunks: runs of changes plus `context` equal lines
// on each side, merging hunks that overlap within 2*context of each other.
fn group_into_hunks(ops: &[Op], context: usize) -> Vec<Vec<Op>> {
    let change_idx: Vec<usize> = ops
        .iter()
        .enumerate()
        .filter(|(_, o)| !matches!(o, Op::Equal { .. }))
        .map(|(i, _)| i)
        .collect();
    if change_idx.is_empty() {
        return Vec::new();
    }

    let mut hunks: Vec<Vec<Op>> = Vec::new();
    let mut start = change_idx[0].saturating_sub(context);
    let mut end = (change_idx[0] + context + 1).min(ops.len());

    for &ci in &change_idx[1..] {
        let lo = ci.saturating_sub(context);
        if lo <= end {
            // Close enough that their context windows touch; keep one hunk.
            end = (ci + context + 1).min(ops.len());
        } else {
            hunks.push(ops[start..end].to_vec());
            start = lo;
            end = (ci + context + 1).min(ops.len());
        }
    }
    hunks.push(ops[start..end].to_vec());
    hunks
}

// Compute the (old_start, old_len, new_start, new_len) header ranges for a hunk
// from the first/last indices it actually touches.
fn hunk_ranges(hunk: &[Op]) -> (usize, usize, usize, usize) {
    let mut old_start = usize::MAX;
    let mut new_start = usize::MAX;
    let mut old_len = 0;
    let mut new_len = 0;

    for op in hunk {
        match op {
            Op::Equal { old, new } => {
                old_start = old_start.min(*old);
                new_start = new_start.min(*new);
                old_len += 1;
                new_len += 1;
            }
            Op::Delete { old } => {
                old_start = old_start.min(*old);
                old_len += 1;
            }
            Op::Insert { new } => {
                new_start = new_start.min(*new);
                new_len += 1;
            }
        }
    }
    let old_start = if old_start == usize::MAX { 0 } else { old_start };
    let new_start = if new_start == usize::MAX { 0 } else { new_start };
    (old_start, old_len, new_start, new_len)
}

/// Apply an edit script to `old`, reconstructing `new`. Useful as a correctness
/// oracle: `apply(old, diff(old, new)) == new` must always hold.
pub fn apply<T: Clone>(old: &[T], new: &[T], ops: &[Op]) -> Vec<T> {
    let mut out = Vec::new();
    for op in ops {
        match op {
            Op::Equal { old: i, .. } => out.push(old[*i].clone()),
            Op::Delete { .. } => {}
            Op::Insert { new: j } => out.push(new[*j].clone()),
        }
    }
    out
}
