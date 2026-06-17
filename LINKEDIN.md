I implemented the Myers O(ND) diff algorithm in Rust, the one that backs git diff and GNU diff -u.

Instead of the easy O(n*m) DP table, it searches the edit graph by edit distance and only tracks the furthest-reaching point per diagonal, so similar files diff in roughly O((n+m)*D). It outputs a real unified diff and matched GNU diff byte for byte on my tests. I verified correctness with a randomized differential test: 3000 random string pairs, checking the script rebuilds the target and that its length equals n + m - 2*LCS against a brute-force LCS oracle.

https://github.com/qusay4421/myers-diff-rs
