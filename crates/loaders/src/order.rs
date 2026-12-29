//! Order of loader versions. Never use it for Minecraft versions: those follow the Mojang list.

use std::cmp::Ordering;

/// Compares versions such as `0.31.0-beta.9` or `26.1.0.0-alpha.10+snapshot-6`.
///
/// Numbers compare as numbers, with any amount of components, and a version without suffix is
/// newer than its betas.
pub(crate) fn compare(a: &str, b: &str) -> Ordering {
    let split = |v: &str| {
        let v = v.split('+').next().unwrap_or_default().to_owned();
        match v.split_once('-') {
            Some((main, suffix)) => (main.to_owned(), Some(suffix.to_owned())),
            None => (v, None),
        }
    };
    let ((main_a, suffix_a), (main_b, suffix_b)) = (split(a), split(b));
    parts(&main_a, &main_b).then_with(|| match (suffix_a, suffix_b) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(a), Some(b)) => parts(&a, &b),
    })
}

fn parts(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.split('.'), b.split('.'));
    loop {
        let order = match (a.next(), b.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => Ordering::Less,
            (Some(_), None) => Ordering::Greater,
            (Some(a), Some(b)) => match (a.parse::<u64>(), b.parse::<u64>()) {
                (Ok(a), Ok(b)) => a.cmp(&b),
                _ => a.cmp(b),
            },
        };
        if order.is_ne() {
            return order;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_real_versions() {
        let sorted = [
            "0.30.1-beta.4",
            "0.30.1",
            "0.31.0-beta.9",
            "0.31.0-beta.10",
            "20.2.3-beta",
            "21.1.4",
            "21.1.77",
            "26.1.0.0-alpha.2+snapshot-1",
            "26.1.0.0-alpha.10+snapshot-6",
            "26.1.0.1-beta",
            "26.4.1.7-beta",
        ];
        assert!(sorted.is_sorted_by(|a, b| compare(a, b).is_lt()));
    }
}
