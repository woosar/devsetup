/// The first dotted version in `text`, e.g. `2.51.0` from `git version 2.51.0.windows.1`.
pub fn first_version(text: &str) -> Option<String> {
    let bytes: Vec<char> = text.chars().collect();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index].is_ascii_digit()
            && (index == 0 || !bytes[index - 1].is_ascii_alphanumeric() || bytes[index - 1] == 'v')
        {
            let start = index;
            while index < bytes.len() && (bytes[index].is_ascii_digit() || bytes[index] == '.') {
                index += 1;
            }
            let candidate: String = bytes[start..index]
                .iter()
                .collect::<String>()
                .trim_end_matches('.')
                .to_string();
            if candidate.contains('.') {
                // keep a prerelease suffix such as -rc1 attached
                let mut end = index;
                if end < bytes.len() && bytes[end] == '-' {
                    end += 1;
                    while end < bytes.len() && bytes[end].is_ascii_alphanumeric() {
                        end += 1;
                    }
                    return Some(bytes[start..end].iter().collect());
                }
                return Some(candidate);
            }
        }
        index += 1;
    }
    None
}

/// The leading numeric parts of a version (`33.0-rc1` -> `[33, 0]`).
pub fn version_parts(text: &str) -> Option<Vec<u64>> {
    let version = first_version(text).or_else(|| {
        text.trim()
            .trim_start_matches('v')
            .parse::<u64>()
            .ok()
            .map(|major| major.to_string())
    })?;
    let numeric = version.split('-').next().unwrap_or_default();
    let parts: Vec<u64> = numeric
        .split('.')
        .map_while(|part| part.parse().ok())
        .collect();
    (!parts.is_empty()).then_some(parts)
}

/// `Some(actual >= minimum)`, or `None` when either side has no version in it.
pub fn version_at_least(actual: &str, minimum: &str) -> Option<bool> {
    let (mut actual, mut minimum) = (version_parts(actual)?, version_parts(minimum)?);
    let length = actual.len().max(minimum.len());
    actual.resize(length, 0);
    minimum.resize(length, 0);
    Some(actual >= minimum)
}

pub fn same_version(left: &str, right: &str) -> bool {
    version_at_least(left, right) == Some(true) && version_at_least(right, left) == Some(true)
}

/// Sort key that also orders the prerelease suffix `version_parts` drops:
/// `11.0.100-preview.7` < `11.0.100-rc.1` < `11.0.100-rc.2` < `11.0.100`. Trailing zero
/// parts do not count (`2.6.1.0` == `2.6.1`), and `rc1`, `rc-1` and `rc.1` are the same.
pub fn release_order(version: &str) -> (Vec<u64>, bool, Vec<(u64, String)>) {
    let version = version.trim().trim_start_matches('v');
    let (numeric, prerelease) = match version.split_once('-') {
        Some((numeric, prerelease)) => (numeric, Some(prerelease)),
        None => (version, None),
    };
    let mut numbers: Vec<u64> = numeric
        .split('.')
        .map_while(|part| part.parse().ok())
        .collect();
    while numbers.last() == Some(&0) {
        numbers.pop();
    }
    let mut labels = Vec::new();
    for chunk in prerelease
        .unwrap_or_default()
        .split(|c: char| !c.is_ascii_alphanumeric())
    {
        let mut rest = chunk;
        while let Some(first) = rest.chars().next() {
            let digits = first.is_ascii_digit();
            let end = rest
                .find(|c: char| c.is_ascii_digit() != digits)
                .unwrap_or(rest.len());
            let (token, tail) = rest.split_at(end);
            labels.push(if digits {
                (token.parse().unwrap_or(u64::MAX), String::new())
            } else {
                (0, token.to_lowercase())
            });
            rest = tail;
        }
    }
    (numbers, prerelease.is_none(), labels)
}

/// Whether `candidate` is a later release than `current`, prereleases included.
pub fn newer_release(candidate: &str, current: &str) -> bool {
    release_order(candidate) > release_order(current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prereleases_sort_before_their_release() {
        let order = [
            "11.0.100-preview.7.25380.108",
            "11.0.100-rc.1.25451.107",
            "11.0.100-rc.2.25502.107",
            "11.0.100",
            "11.0.101",
        ];
        assert!(order.windows(2).all(|pair| newer_release(pair[1], pair[0])));
    }

    #[test]
    fn release_spellings_compare_equal() {
        assert_eq!(release_order("2.6.1.0"), release_order("v2.6.1"));
        assert_eq!(release_order("34.0-rc1"), release_order("34.0-rc-1"));
        assert!(newer_release("1.92.0-beta.10", "1.92.0-beta.9"));
    }
}
