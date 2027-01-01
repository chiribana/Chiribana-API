//! Read-only paging over an ascending, possibly sparse, sequence of retained records.
use crate::contract::ApiError;
use serde::de::DeserializeOwned;

pub(crate) fn filter<T: DeserializeOwned>(raw: &str) -> Result<T, ApiError> {
    let invalid =
        || ApiError::new("invalid_arguments", "expected a page filter object up to 16 KiB");
    if raw.len() > 16384 || !raw.trim_start().starts_with('{') {
        return Err(invalid());
    }
    serde_json::from_str(raw).map_err(|_| invalid())
}

pub(crate) fn default_limit() -> usize {
    32
}

pub(crate) fn check_limit(limit: usize) -> Result<(), ApiError> {
    if !(1..=64).contains(&limit) {
        return Err(ApiError::new("invalid_arguments", "expected limit 1..64"));
    }
    Ok(())
}

pub(crate) enum Window {
    After(u64),
    Before(Option<u64>),
}

pub(crate) struct Page<'a, T> {
    pub rows: Vec<&'a T>,
    pub cursor: u64,
    pub more: bool,
    pub gap: bool,
}

pub(crate) fn scan<T>(
    records: &[T],
    watermark: u64,
    window: Window,
    limit: usize,
    id: impl Fn(&T) -> u64,
    matches: impl Fn(&T) -> bool,
) -> Result<Page<'_, T>, ApiError> {
    check_limit(limit)?;
    // Both stores validate on load, before filtering or modifying any records.
    debug_assert!(crate::state::validate_sequence(records.iter().map(&id), watermark).is_ok());
    let (low, high, reverse) = match window {
        Window::After(since) if since > watermark => {
            return Err(ApiError::new("invalid_arguments", "cursor beyond event history"));
        }
        Window::After(since) => (since, watermark, false),
        Window::Before(before) => {
            (0, before.map_or(watermark, |v| watermark.min(v.saturating_sub(1))), true)
        }
    };
    let start = records.partition_point(|r| id(r) <= low);
    let end = records.partition_point(|r| id(r) <= high);
    let range = &records[start..end];
    let selected = range.iter().filter(|r| matches(r));
    let mut rows: Vec<_> = if reverse {
        selected.rev().take(limit + 1).collect()
    } else {
        selected.take(limit + 1).collect()
    };
    let more = rows.len() > limit;
    rows.truncate(limit);
    // The lookahead belongs to the next page. Include filtered-out IDs when detecting holes.
    let cursor = if more {
        id(rows[limit - 1])
    } else if reverse {
        0
    } else {
        high
    };
    let (expected, retained) = if reverse {
        (high - cursor.saturating_sub(1), range.len() - range.partition_point(|r| id(r) < cursor))
    } else {
        (cursor - low, range.partition_point(|r| id(r) <= cursor))
    };
    Ok(Page { rows, cursor, more, gap: expected > retained as u64 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparse_history_partitions_every_match_once_in_either_direction() {
        for mask in 0..128 {
            let ids: Vec<u64> = (1..=7).filter(|n| mask & (1 << (n - 1)) != 0).collect();
            for reverse in [false, true] {
                for limit in 1..=4 {
                    let mut expected: Vec<_> = ids.iter().copied().filter(|n| n % 2 == 1).collect();
                    if reverse {
                        expected.reverse();
                    }
                    let mut seen = Vec::new();
                    let mut cursor = if reverse { 8 } else { 0 };
                    loop {
                        let window = if reverse {
                            Window::Before(Some(cursor))
                        } else {
                            Window::After(cursor)
                        };
                        let page = scan(&ids, 7, window, limit, |n| *n, |n| n % 2 == 1).unwrap();
                        assert!(page.rows.len() <= limit);
                        let missing = (1..=7).any(|n| {
                            let scanned = if reverse {
                                n >= page.cursor && n < cursor
                            } else {
                                n > cursor && n <= page.cursor
                            };
                            scanned && !ids.contains(&n)
                        });
                        assert_eq!(page.gap, missing);
                        seen.extend(page.rows.into_iter().copied());
                        assert_eq!(page.more, seen.len() < expected.len());
                        if !page.more {
                            assert_eq!(page.cursor, if reverse { 0 } else { 7 });
                            break;
                        }
                        assert_eq!(seen.last(), Some(&page.cursor));
                        assert!(if reverse { page.cursor < cursor } else { page.cursor > cursor });
                        cursor = page.cursor;
                    }
                    assert_eq!(seen, expected);
                }
            }
        }
    }

    #[test]
    fn cursor_boundaries_and_new_records() {
        let run = |window| scan(&[1, 2, 3, 4], 4, window, 2, |n| *n, |_| true).unwrap();
        assert_eq!(run(Window::Before(None)).rows, [&4, &3]);
        assert_eq!(run(Window::Before(Some(3))).rows, [&2, &1]);
        assert!(run(Window::Before(Some(0))).rows.is_empty());
        assert_eq!(run(Window::After(3)).rows, [&4]);
        let ids = [u64::MAX - 1, u64::MAX];
        let page = scan(&ids, u64::MAX, Window::After(u64::MAX - 2), 1, |n| *n, |_| true).unwrap();
        assert!(page.more && !page.gap);
        assert_eq!(page.cursor, u64::MAX - 1);
        let page = scan(&ids, u64::MAX, Window::Before(None), 1, |n| *n, |_| true).unwrap();
        assert_eq!(page.cursor, u64::MAX);
        assert!(page.more && !page.gap);
    }

    #[test]
    fn invalid_history_and_limits_are_rejected() {
        for ids in [&[0, 1], &[2, 1], &[1, 1], &[1, 4]] {
            assert!(crate::state::validate_sequence(ids.iter().copied(), 3).is_err());
        }
        for (cursor, limit) in [(0, 0), (0, 65), (4, 1)] {
            assert!(scan(&[1, 2, 3], 3, Window::After(cursor), limit, |n| *n, |_| true).is_err());
        }
    }
}
