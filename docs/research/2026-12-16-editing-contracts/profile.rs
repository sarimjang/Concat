//! S0 concat-31r.9：最小本次創作意圖驗證器（非 NLP）。
//! 只保留使用者本次明示的意圖與鎖定，並只接受來源驗證且有實值的分享數；
//! 不推斷長期偏好，也不把未知補成零。

pub struct Profile {
    pub pace_up: bool,
    pub lock_timing: bool,
    pub reduce_motion: bool,
    pub measured_shares: Option<u64>,
}

pub fn profile(
    pace_up: bool,
    lock_timing: bool,
    reduce_motion: bool,
    shares: Option<u64>,
    verified: bool,
) -> Profile {
    Profile {
        pace_up,
        lock_timing,
        reduce_motion,
        measured_shares: if verified { shares } else { None },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_explicit_intents_and_locks() {
        let p = profile(true, true, false, None, false);
        assert!(p.pace_up);
        assert!(p.lock_timing);
        assert!(!p.reduce_motion);
        assert_eq!(p.measured_shares, None);
    }

    #[test]
    fn pace_and_reduced_motion_are_separate() {
        // 節奏與減少動態各自保留，加快剪輯節奏不代表允許更多動效。
        let p = profile(true, false, true, None, false);
        assert!(p.pace_up);
        assert!(p.reduce_motion);
    }

    #[test]
    fn keeps_verified_true_zero() {
        let p = profile(false, false, false, Some(0), true);
        assert_eq!(p.measured_shares, Some(0));
    }

    #[test]
    fn drops_unverified_or_missing_shares() {
        assert_eq!(
            profile(false, false, false, Some(7), false).measured_shares,
            None
        );
        assert_eq!(
            profile(false, false, false, None, true).measured_shares,
            None
        );
    }

    #[test]
    fn episode_switch_does_not_inherit() {
        let first = profile(true, false, false, Some(12), true);
        let second = profile(false, false, true, None, false);
        assert!(!second.pace_up);
        assert!(second.reduce_motion);
        assert_eq!(second.measured_shares, None);
        assert_eq!(first.measured_shares, Some(12));
    }
}
