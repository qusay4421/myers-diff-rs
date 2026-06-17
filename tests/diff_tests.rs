use myers_diff::{apply, diff, edit_distance, unified_diff, Op};

// Brute-force longest-common-subsequence length via the classic DP table. The
// minimal edit distance must equal n + m - 2*LCS, so this is our ground truth.
fn lcs_len<T: PartialEq>(a: &[T], b: &[T]) -> usize {
    let n = a.len();
    let m = b.len();
    let mut dp = vec![vec![0usize; m + 1]; n + 1];
    for i in 0..n {
        for j in 0..m {
            dp[i + 1][j + 1] = if a[i] == b[j] {
                dp[i][j] + 1
            } else {
                dp[i + 1][j].max(dp[i][j + 1])
            };
        }
    }
    dp[n][m]
}

// Deterministic PRNG so the randomized tests are reproducible.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

#[test]
fn empty_inputs() {
    let a: Vec<u8> = vec![];
    let b: Vec<u8> = vec![];
    assert!(diff(&a, &b).is_empty());
}

#[test]
fn identical_is_all_equal() {
    let a = [1, 2, 3, 4];
    let ops = diff(&a, &a);
    assert_eq!(edit_distance(&ops), 0);
    assert!(ops.iter().all(|o| matches!(o, Op::Equal { .. })));
    assert_eq!(apply(&a, &a, &ops), a.to_vec());
}

#[test]
fn pure_insertion() {
    let a: Vec<u8> = vec![];
    let b = vec![1u8, 2, 3];
    let ops = diff(&a, &b);
    assert_eq!(edit_distance(&ops), 3);
    assert!(ops.iter().all(|o| matches!(o, Op::Insert { .. })));
    assert_eq!(apply(&a, &b, &ops), b);
}

#[test]
fn pure_deletion() {
    let a = vec![1u8, 2, 3];
    let b: Vec<u8> = vec![];
    let ops = diff(&a, &b);
    assert_eq!(edit_distance(&ops), 3);
    assert!(ops.iter().all(|o| matches!(o, Op::Delete { .. })));
    assert_eq!(apply(&a, &b, &ops), b);
}

#[test]
fn classic_myers_example() {
    // The "ABCABBA" -> "CBABAC" example from the paper has edit distance 5.
    let a: Vec<char> = "ABCABBA".chars().collect();
    let b: Vec<char> = "CBABAC".chars().collect();
    let ops = diff(&a, &b);
    assert_eq!(edit_distance(&ops), 5);
    assert_eq!(apply(&a, &b, &ops), b);
}

#[test]
fn distance_is_minimal_vs_lcs() {
    // For any pair, a shortest script has distance n + m - 2*LCS.
    let cases: &[(&str, &str)] = &[
        ("kitten", "sitting"),
        ("", "abc"),
        ("abc", ""),
        ("aaaa", "aa"),
        ("the quick brown fox", "the lazy brown dog"),
        ("xyz", "xyz"),
    ];
    for (a, b) in cases {
        let av: Vec<char> = a.chars().collect();
        let bv: Vec<char> = b.chars().collect();
        let ops = diff(&av, &bv);
        let expected = av.len() + bv.len() - 2 * lcs_len(&av, &bv);
        assert_eq!(edit_distance(&ops), expected, "case {a:?} -> {b:?}");
        assert_eq!(apply(&av, &bv, &ops), bv);
    }
}

#[test]
fn randomized_apply_and_minimality() {
    let mut rng = Lcg(0x1234_5678_9abc_def0);
    // Small alphabet forces frequent matches, so scripts are non-trivial.
    let alphabet = b"abcd";
    for _ in 0..3000 {
        let la = rng.below(9) as usize;
        let lb = rng.below(9) as usize;
        let a: Vec<u8> = (0..la).map(|_| alphabet[rng.below(4) as usize]).collect();
        let b: Vec<u8> = (0..lb).map(|_| alphabet[rng.below(4) as usize]).collect();

        let ops = diff(&a, &b);

        // Oracle 1: applying the script reconstructs b exactly.
        assert_eq!(apply(&a, &b, &ops), b, "a={a:?} b={b:?}");

        // Oracle 2: the script is genuinely shortest.
        let expected = a.len() + b.len() - 2 * lcs_len(&a, &b);
        assert_eq!(edit_distance(&ops), expected, "a={a:?} b={b:?}");

        // Oracle 3: kept elements actually match across the two sides.
        for op in &ops {
            if let Op::Equal { old, new } = op {
                assert_eq!(a[*old], b[*new]);
            }
        }
    }
}

#[test]
fn ops_are_index_consistent() {
    // Equal/Delete old-indices and Equal/Insert new-indices must each be a
    // strictly increasing cover of 0..n and 0..m respectively.
    let a: Vec<char> = "aXbYc".chars().collect();
    let b: Vec<char> = "aZbc".chars().collect();
    let ops = diff(&a, &b);

    let mut old_seen = Vec::new();
    let mut new_seen = Vec::new();
    for op in &ops {
        match op {
            Op::Equal { old, new } => {
                old_seen.push(*old);
                new_seen.push(*new);
            }
            Op::Delete { old } => old_seen.push(*old),
            Op::Insert { new } => new_seen.push(*new),
        }
    }
    assert_eq!(old_seen, (0..a.len()).collect::<Vec<_>>());
    assert_eq!(new_seen, (0..b.len()).collect::<Vec<_>>());
}

#[test]
fn unified_diff_identical_is_none() {
    assert!(unified_diff("a\nb\n", "a\nb\n", "x", "y", 3).is_none());
}

#[test]
fn unified_diff_basic_shape() {
    let old = "one\ntwo\nthree\nfour\n";
    let new = "one\n2\nthree\nfour\n";
    let d = unified_diff(old, new, "a.txt", "b.txt", 1).unwrap();
    assert!(d.starts_with("--- a.txt\n+++ b.txt\n"));
    assert!(d.contains("@@ -"));
    assert!(d.contains("-two"));
    assert!(d.contains("+2"));
    // With context 1 the untouched first/last lines stay out of the hunk.
    assert!(d.contains(" one"));
    assert!(!d.contains(" four"));
}

#[test]
fn unified_diff_splits_distant_hunks() {
    // Two changes far apart should produce two separate @@ headers.
    let old: String = (0..20).map(|i| format!("line{i}\n")).collect();
    let mut new_lines: Vec<String> = (0..20).map(|i| format!("line{i}")).collect();
    new_lines[1] = "CHANGED1".into();
    new_lines[18] = "CHANGED18".into();
    let new: String = new_lines.iter().map(|l| format!("{l}\n")).collect();

    let d = unified_diff(&old, &new, "a", "b", 2).unwrap();
    let hunks = d.matches("@@ -").count();
    assert_eq!(hunks, 2, "diff was:\n{d}");
}

#[test]
fn diff_works_on_bytes() {
    let a = b"hello world";
    let b = b"hello there";
    let ops = diff(a, b);
    assert_eq!(apply(a, b, &ops), b.to_vec());
}
