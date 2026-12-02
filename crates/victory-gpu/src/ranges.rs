//! Range subtraction for GPU-to-CPU copies. Ranges are half-open.

/// `[from, to)` without `skip`, in order.
pub(crate) fn outside(from: usize, to: usize, mut skip: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
    skip.sort_unstable();
    outside_sorted(from, to, &skip)
}

/// As [`outside`], but the ranges have already been sorted by start and end.
/// A caller processing many pieces can sort once rather than once per piece.
pub(crate) fn outside_sorted(from: usize, to: usize, skip: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut at = from;
    for &(a, b) in skip {
        if b <= at {
            continue;
        }
        if a >= to {
            break;
        }
        if a > at {
            out.push((at, a));
        }
        at = at.max(b);
    }
    if at < to {
        out.push((at, to));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Previously, a piece first filtered its ranges and then sorted them.
    /// Check the same results, including duplicates and overlapping ranges.
    #[test]
    fn shared_sorted_ranges_match_per_piece_filter_and_sort() {
        let mut seed = 0x2345_9876_u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for _ in 0..10_000 {
            let mut skip = Vec::new();
            for _ in 0..(next() % 60) {
                let a = (next() % 600) as usize;
                let b = a + (next() % 100) as usize;
                skip.push((a, b));
                if next() % 7 == 0 { skip.push((a, b)); }
            }
            let lo = (next() % 600) as usize;
            let hi = lo + 1 + (next() % 100) as usize;
            let near = skip.iter().copied().filter(|&(a, b)| a < hi && b > lo).collect();
            let expected = outside(lo, hi, near);
            skip.sort_unstable();
            assert_eq!(outside_sorted(lo, hi, &skip), expected, "lo={lo}, hi={hi}, skip={skip:?}");
        }
    }

    #[test]
    fn covers_edges_overlaps_and_empty_inputs() {
        assert_eq!(outside(10, 50, vec![]), vec![(10, 50)]);
        assert_eq!(outside(10, 50, vec![(0, 10), (50, 60)]), vec![(10, 50)]);
        assert_eq!(outside(10, 50, vec![(30, 35), (0, 12), (34, 40), (48, 99)]), vec![(12, 30), (40, 48)]);
        assert_eq!(outside(10, 50, vec![(0, 99)]), vec![]);
    }
}
