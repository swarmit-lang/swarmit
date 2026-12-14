pub(super) fn closest_matches(target: &str, candidates: &[String]) -> Vec<String> {
    let max_dist = if target.len() <= 3 { 1 } else { 2 };
    let mut scored: Vec<(usize, &String)> = candidates
        .iter()
        .filter_map(|c| {
            let d = levenshtein(target, c);
            if d <= max_dist && c != target {
                Some((d, c))
            } else {
                None
            }
        })
        .collect();
    scored.sort_by_key(|(d, s)| (*d, s.as_str()));
    scored.into_iter().take(3).map(|(_, s)| s.clone()).collect()
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut dp = vec![vec![0; b.len() + 1]; a.len() + 1];
    for (i, row) in dp.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in dp[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            dp[i][j] = (dp[i - 1][j] + 1)
                .min(dp[i][j - 1] + 1)
                .min(dp[i - 1][j - 1] + cost);
        }
    }
    dp[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_close_typos_and_excludes_exact_match() {
        let candidates = vec![
            "count".into(),
            "county".into(),
            "limit".into(),
            "cont".into(),
        ];
        let matches = closest_matches("cont", &candidates);
        assert_eq!(matches, vec!["count".to_string(), "county".to_string()]);
    }
}
