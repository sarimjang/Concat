//! 連續合成觀測摘要：把同版、依序覆蓋的取樣濃縮成可判斷的證據旗標。
//! 只做觀測摘要，不做剪輯決策；不使用外部 crate。

/// 一個取樣點。`tick` 是序列位置，`speech` 為 `None` 表示聲音未知。
#[derive(Debug, Clone, Copy)]
pub struct Sample {
    pub tick: u32,
    pub version: u32,
    pub speech: Option<bool>,
    pub running: bool,
    pub action: bool,
    pub update: bool,
    pub consent: bool,
    pub sensitive: bool,
}

/// 摘要結果。`complete` 只表示覆蓋與版本可核；其餘旗標是風險保留。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Evidence {
    pub complete: bool,
    pub speech: bool,
    pub running: bool,
    pub action: bool,
    pub update: bool,
    pub consent: bool,
    pub sensitive: bool,
}

pub fn summarize(samples: &[Sample], version: u32, expected: u32) -> Evidence {
    // 完整覆蓋：非空、依序 0..expected、無重複且同版、speech 全部已知。
    let mut complete = !samples.is_empty() && samples.len() == expected as usize;
    for (index, sample) in samples.iter().enumerate() {
        if sample.tick as usize != index || sample.version != version || sample.speech.is_none() {
            complete = false;
        }
    }
    // 任一命中即保留：不因缺測、回復原狀或版本不符而抹去風險。
    let any = |hit: fn(&Sample) -> bool| samples.iter().any(hit);
    Evidence {
        complete,
        speech: any(|s| s.speech == Some(true)),
        running: complete && samples.iter().all(|s| s.running),
        action: any(|s| s.action),
        update: any(|s| s.update),
        consent: any(|s| s.consent),
        sensitive: any(|s| s.sensitive),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const V: u32 = 7;

    fn sample(tick: u32) -> Sample {
        Sample {
            tick,
            version: V,
            speech: Some(false),
            running: true,
            action: false,
            update: false,
            consent: false,
            sensitive: false,
        }
    }

    fn classic(expected: u32) -> Vec<Sample> {
        (0..expected).map(sample).collect()
    }

    #[test]
    fn complete_ordered_same_version_known_speech() {
        let e = summarize(&classic(3), V, 3);
        assert!(e.complete);
        assert!(e.running);
        assert!(!e.speech && !e.action && !e.update && !e.consent && !e.sensitive);
    }

    #[test]
    fn gap_breaks_complete_but_keeps_risk() {
        // 缺口：缺 tick 1；tick 0 的暫時授權不得因後續缺測或回復原狀而消失。
        let mut first = sample(0);
        first.consent = true;
        let mut later = sample(2);
        later.consent = false;
        let e = summarize(&[first, later], V, 3);
        assert!(!e.complete);
        assert!(!e.running);
        assert!(e.consent);
    }

    #[test]
    fn duplicate_and_out_of_order_break_complete() {
        // 亂序
        let e = summarize(&[sample(1), sample(0), sample(2)], V, 3);
        assert!(!e.complete);
        // 重複：長度足夠但 tick 1 重複、tick 2 缺少
        let e = summarize(&[sample(0), sample(1), sample(1)], V, 3);
        assert!(!e.complete);
    }

    #[test]
    fn cross_version_breaks_complete_but_keeps_update() {
        // 跨版：晚到的更新不因版本不符被抹去。
        let mut late = sample(1);
        late.version = V + 1;
        late.update = true;
        let e = summarize(&[sample(0), late], V, 2);
        assert!(!e.complete);
        assert!(!e.running);
        assert!(e.update);
    }

    #[test]
    fn missing_speech_breaks_complete() {
        // 缺音：speech 未知不等於無聲。
        let mut muted = sample(1);
        muted.speech = None;
        let e = summarize(&[sample(0), muted], V, 2);
        assert!(!e.complete);
        assert!(!e.speech);
    }

    #[test]
    fn empty_zero_and_out_of_range_are_incomplete() {
        assert!(!summarize(&[], V, 0).complete);
        assert!(!summarize(&[], V, 1).complete);
        // tick 1 越界（expected 只到 0）
        assert!(!summarize(&[sample(0), sample(1)], V, 1).complete);
    }

    #[test]
    fn running_requires_every_sample_running() {
        let mut idle = sample(1);
        idle.running = false;
        let e = summarize(&[sample(0), idle], V, 2);
        assert!(e.complete);
        assert!(!e.running);
    }

    #[test]
    fn silent_action_is_kept_without_speech() {
        // 相同操作有無伴隨語音都要保留，兩種證據互不覆蓋。
        for speech in [false, true] {
            let mut click = sample(0);
            click.speech = Some(speech);
            click.action = true;
            let e = summarize(&[click], V, 1);
            assert!(e.complete);
            assert_eq!(e.speech, speech);
            assert!(e.action);
        }
    }

    #[test]
    fn first_result_and_sensitive_are_sticky() {
        // 首次結果：只出現一幀也要保留；敏感區不被後續正常畫面覆蓋。
        let mut hit = sample(0);
        hit.update = true;
        hit.sensitive = true;
        let e = summarize(&[hit, sample(1), sample(2)], V, 3);
        assert!(e.update);
        assert!(e.sensitive);
    }

    #[test]
    fn flags_survive_incompleteness() {
        let mut hit = sample(5);
        hit.action = true;
        hit.consent = true;
        let e = summarize(&[hit], V, 3);
        assert!(!e.complete);
        assert!(e.action && e.consent);
    }
}
