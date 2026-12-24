// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! `module-wide-source-v1`: which moment of its source a video in a module
//! shows. Ordinary clips keep the map they have.

use crate::{Interval, Ratio128, Time128, WideTimeError};

/// The exact source time that is on at `module_time` for a video that starts
/// at `module_start` and plays `source` at a constant `rate`, which has to be
/// above 0. `None` before it starts and from the moment it ends.
///
/// ```
/// use concat_core::{Interval, Ratio128, Time128, wide_source_time};
///
/// let at = |num, den| Time128::new(num, den).unwrap();
/// let source = Interval::new(at(5, 1), at(6, 1)).unwrap();
/// let double = Ratio128::new(2, 1).unwrap();
/// let shown = |module_time| wide_source_time(module_time, at(1, 12), source, double);
/// assert_eq!(shown(at(1, 6)), Ok(Some(at(31, 6))));
/// assert_eq!(shown(at(7, 12)), Ok(None));
/// ```
pub fn wide_source_time(
    module_time: Time128,
    module_start: Time128,
    source: Interval,
    rate: Ratio128,
) -> Result<Option<Time128>, WideTimeError> {
    if rate.num() <= 0 {
        return Err(WideTimeError::InvalidValue(
            "a constant rate must be above 0".into(),
        ));
    }
    let end = module_start.checked_add(source.len()?.checked_div_ratio(rate)?)?;
    // Compared before it is subtracted: far from the video there may be no
    // difference to represent.
    if module_time < module_start || module_time >= end {
        return Ok(None);
    }
    let played = module_time
        .checked_sub(module_start)?
        .checked_mul_ratio(rate)?;
    let shown = source.start().checked_add(played)?;
    if !source.contains(shown) {
        let why = format!("source time {shown:?} is outside {source:?}");
        return Err(WideTimeError::NumericRepresentability(why));
    }
    Ok(Some(shown))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(num: i128, den: i128) -> Time128 {
        Time128::new(num, den).unwrap()
    }

    fn shown(at: Time128, start: Time128, source: [Time128; 2], rate: [i128; 2]) -> Shown {
        let source = Interval::new(source[0], source[1]).unwrap();
        wide_source_time(at, start, source, Ratio128::new(rate[0], rate[1]).unwrap())
    }

    type Shown = Result<Option<Time128>, WideTimeError>;

    #[test]
    fn a_video_shows_its_source_from_its_start_until_its_end() {
        let at = |module_time| shown(module_time, t(1, 12), [t(5, 1), t(6, 1)], [2, 1]);
        assert_eq!(at(t(1, 6)), Ok(Some(t(31, 6))));
        assert_eq!(at(t(1, 12)), Ok(Some(t(5, 1))), "its first moment");
        assert_eq!(at(t(7, 12)), Ok(None), "its end is not part of it");
        assert_eq!(at(t(83, 1000)), Ok(None), "not on yet");
        // The last tenth of a microsecond, with nothing rounded away.
        let last = t(5_833_333, 10_000_000);
        assert_eq!(at(last), Ok(Some(t(89_999_999, 15_000_000))));
    }

    #[test]
    fn a_time_that_cannot_be_represented_is_refused_not_wrapped() {
        let far = t(Time128::MAX, 1);
        let refused =
            |shown: Shown| matches!(shown, Err(WideTimeError::NumericRepresentability(_)));
        assert!(refused(shown(t(0, 1), far, [t(0, 1), t(1, 1)], [1, 1])));
        // Compared, not subtracted: this far off there is no difference.
        let before = t(-Time128::MAX, 1);
        assert_eq!(shown(before, t(3, 1), [t(0, 1), t(1, 1)], [1, 1]), Ok(None));
        let odd = [t(1, Time128::MAX), t(1, 1)];
        assert!(refused(shown(t(1, 3), t(0, 1), odd, [1, 1])));
        for rate in [[0, 1], [-1, 1]] {
            let shown = shown(t(0, 1), t(0, 1), [t(0, 1), t(1, 1)], rate);
            assert!(matches!(shown, Err(WideTimeError::InvalidValue(_))));
        }
    }
}
