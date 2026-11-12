// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! What Jev has cost this month: a file a month in the data folder,
//! `jev-usage/<YYYY-MM>.tsv`, with a line for each answered call - when,
//! which model, how many input tokens - and nothing of what was asked.
//!
//! Lines are only ever added, each in one write to a file opened for
//! appending, so two Concats on one machine record side by side without a
//! lock and neither loses the other's line. A new month is a new file,
//! which is how the spend starts again from zero.

use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::dirs::AppDirs;

/// What one input token costs, in billionths of a US dollar: US$0.042 a
/// million, TypeSafe's published price on 2026-10-26. Output is free. In
/// whole numbers, so that a spend exactly at the budget is at it and not a
/// rounding error either side of it.
pub(crate) const NANO_USD_PER_TOKEN: u64 = 42;

/// The folder in the data folder that holds the usage files.
const FOLDER: &str = "jev-usage";

/// This machine's record of what Jev has been asked to do.
pub(crate) struct Ledger {
    folder: PathBuf,
}

impl Ledger {
    pub(crate) fn new(dirs: &AppDirs) -> Ledger {
        Ledger {
            folder: dirs.data.join(FOLDER),
        }
    }

    /// The usage file for the UTC month of `at`.
    pub(crate) fn file(&self, at: SystemTime) -> PathBuf {
        self.folder.join(format!("{}.tsv", month(at)))
    }

    /// The input tokens recorded in the UTC month of `at`: none when the
    /// month has no file yet. A line that does not read as a record, such as
    /// one cut short by a crash, is skipped. An error when the file is there
    /// but cannot be read.
    pub(crate) fn tokens(&self, at: SystemTime) -> std::io::Result<u64> {
        let bytes = match std::fs::read(self.file(at)) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            Err(error) => return Err(error),
        };
        Ok(bytes
            .split(|&byte| byte == b'\n')
            .filter_map(line_tokens)
            .fold(0, u64::saturating_add))
    }

    /// The usage file for the UTC month of `at`, open for adding lines,
    /// with the folder and the file made when they are missing. A call opens
    /// it before it is sent: a file that cannot be opened would leave the
    /// call unrecorded, and the budget unable to refuse the next.
    pub(crate) fn open(&self, at: SystemTime) -> std::io::Result<Usage> {
        std::fs::create_dir_all(&self.folder)?;
        let path = self.file(at);
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)?;
        Ok(Usage { file, path })
    }

    /// Adds the line for a call that `model` answered at `at` for `tokens`
    /// input tokens.
    #[cfg(test)]
    pub(crate) fn record(&self, at: SystemTime, model: &str, tokens: u64) -> std::io::Result<()> {
        self.open(at)?.add(at, model, tokens)
    }
}

/// A month's usage file, open for adding lines.
pub(crate) struct Usage {
    file: std::fs::File,
    path: PathBuf,
}

impl Usage {
    /// Adds the line for a call that `model` answered at `at` for `tokens`
    /// input tokens, in one write, so that two Concats adding lines side by
    /// side never interleave them.
    pub(crate) fn add(&mut self, at: SystemTime, model: &str, tokens: u64) -> std::io::Result<()> {
        let line = format!("{}\t{}\t{tokens}\n", unix_seconds(at), field(model));
        self.file.write_all(line.as_bytes())
    }

    /// Where the file is, for a message.
    pub(crate) fn path(&self) -> &std::path::Path {
        &self.path
    }
}

/// The UTC month of `at`, as `YYYY-MM`.
pub(crate) fn month(at: SystemTime) -> String {
    let days = unix_seconds(at) / 86_400;
    let (year, month, _) = crate::logs::civil(days);
    format!("{year:04}-{month:02}")
}

/// What `tokens` input tokens cost, in billionths of a US dollar.
pub(crate) fn nano_usd(tokens: u64) -> u64 {
    tokens.saturating_mul(NANO_USD_PER_TOKEN)
}

/// A budget of `usd` US dollars in billionths of one, to the nearest. Not a
/// number, or not above zero, is zero.
pub(crate) fn budget_nano_usd(usd: f64) -> u64 {
    if usd.is_finite() && usd > 0.0 {
        (usd * 1e9).round() as u64
    } else {
        0
    }
}

/// `at` in whole seconds since 1970; a clock set before then counts as 1970.
fn unix_seconds(at: SystemTime) -> i64 {
    at.duration_since(UNIX_EPOCH).map_or(0, |since| {
        i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
    })
}

/// `text` fit for a field of a line: anything but visible ASCII becomes
/// `_`, so that no model name a server sends can add a tab or a line. A
/// text already fit comes back as it was.
pub(crate) fn field(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_ascii_graphic() { c } else { '_' })
        .collect()
}

/// The tokens on one line of a usage file, when it is a record: seconds,
/// a model and a count of tokens, between tabs.
fn line_tokens(line: &[u8]) -> Option<u64> {
    let mut fields = std::str::from_utf8(line).ok()?.split('\t');
    let (Some(seconds), Some(_model), Some(tokens), None) =
        (fields.next(), fields.next(), fields.next(), fields.next())
    else {
        return None;
    };
    seconds.parse::<i64>().ok()?;
    tokens.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// The moment `seconds` after 1970 began.
    fn at(seconds: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(seconds)
    }

    /// The last second of October 2026, UTC.
    const OCTOBER: u64 = 1_793_491_199;

    fn scratch() -> (tempfile::TempDir, Ledger) {
        let folder = tempfile::tempdir().expect("a scratch folder");
        let ledger = Ledger::new(&AppDirs::under(folder.path()));
        (folder, ledger)
    }

    #[test]
    fn a_month_is_the_utc_month() {
        assert_eq!(month(at(OCTOBER)), "2026-10");
        assert_eq!(month(at(OCTOBER + 1)), "2026-11");
        assert_eq!(month(at(1_798_761_599)), "2026-12");
        assert_eq!(month(at(1_798_761_600)), "2027-01");
        // 2028-02-29, a leap day.
        assert_eq!(month(at(1_835_438_400)), "2028-02");
    }

    #[test]
    fn a_spend_and_a_budget_are_whole_billionths() {
        assert_eq!(nano_usd(1_000_000), 42_000_000);
        assert_eq!(budget_nano_usd(0.04), 40_000_000);
        assert_eq!(budget_nano_usd(0.042), 42_000_000);
        assert_eq!(budget_nano_usd(0.05), 50_000_000);
        assert_eq!(budget_nano_usd(1.0), 1_000_000_000);
        for nothing in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(budget_nano_usd(nothing), 0, "{nothing}");
        }
    }

    #[test]
    fn each_record_is_one_line_of_three_fields() {
        let (_folder, ledger) = scratch();
        ledger
            .record(at(OCTOBER), "jev-1.14.0", 2563)
            .expect("recorded");
        ledger
            .record(at(OCTOBER), "jev-1.14.1", 100)
            .expect("recorded");
        let text = std::fs::read_to_string(ledger.file(at(OCTOBER))).expect("the file");
        assert_eq!(
            text,
            "1793491199\tjev-1.14.0\t2563\n1793491199\tjev-1.14.1\t100\n"
        );
        assert!(ledger.file(at(OCTOBER)).ends_with("jev-usage/2026-10.tsv"));
        assert_eq!(ledger.tokens(at(OCTOBER)).expect("read"), 2663);
    }

    #[test]
    fn a_new_month_starts_from_zero() {
        let (_folder, ledger) = scratch();
        ledger
            .record(at(OCTOBER), "jev-1.14.0", 30_000_000)
            .expect("recorded");
        assert_eq!(ledger.tokens(at(OCTOBER)).expect("read"), 30_000_000);
        assert_eq!(ledger.tokens(at(OCTOBER + 1)).expect("no file"), 0);
    }

    #[test]
    fn a_line_that_is_not_a_record_is_skipped() {
        let (_folder, ledger) = scratch();
        std::fs::create_dir_all(&ledger.folder).expect("the folder");
        let mut text = b"1793400000\tjev-1.14.0\t100\n".to_vec();
        text.extend_from_slice(b"not a record\n\xff\xfe\n1793400000\tjev-1.14.0\n");
        text.extend_from_slice(b"1793400000\tjev-1.14.0\t5\textra\n");
        text.extend_from_slice(b"1793400001\tjev-1.14.0\t200\n1793400002\tjev-1.14.0\t3");
        std::fs::write(ledger.file(at(OCTOBER)), text).expect("written");
        // The last line, cut before its line break, still reads.
        assert_eq!(ledger.tokens(at(OCTOBER)).expect("read"), 303);
    }

    #[test]
    fn a_model_cannot_break_a_line() {
        let (_folder, ledger) = scratch();
        ledger
            .record(at(OCTOBER), "jev\t1\n99\tx", 5)
            .expect("recorded");
        let text = std::fs::read_to_string(ledger.file(at(OCTOBER))).expect("the file");
        assert_eq!(text, "1793491199\tjev_1_99_x\t5\n");
        assert_eq!(ledger.tokens(at(OCTOBER)).expect("read"), 5);
    }
}
