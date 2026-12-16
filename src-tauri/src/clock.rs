use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) const MINUTE_MS: u64 = 60_000;
pub(crate) const HOUR_MS: u64 = 60 * MINUTE_MS;
pub(crate) const DAY_MS: u64 = 24 * HOUR_MS;

pub(crate) fn epoch_ms(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

pub(crate) fn now() -> u64 {
    epoch_ms(SystemTime::now())
}

pub fn ago(now_ms: u64, at: u64) -> String {
    match now_ms.saturating_sub(at) / 1000 {
        0..60 => "just now".into(),
        s @ 60..3600 => format!("{}m ago", s / 60),
        s @ 3600..86400 => format!("{}h ago", s / 3600),
        s => format!("{}d ago", s / 86400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn ago_reads_in_the_largest_whole_unit() {
        let now = 10 * DAY_MS;
        assert_eq!(ago(now, now), "just now");
        assert_eq!(ago(now, now + 5_000), "just now", "a time ahead of now");
        assert_eq!(ago(now, now - 59_999), "just now");
        assert_eq!(ago(now, now - MINUTE_MS), "1m ago");
        assert_eq!(ago(now, now - HOUR_MS + 1), "59m ago");
        assert_eq!(ago(now, now - HOUR_MS), "1h ago");
        assert_eq!(ago(now, now - DAY_MS), "1d ago");
        assert_eq!(ago(now, 0), "10d ago");
    }

    #[test]
    fn epoch_ms_counts_from_1970_and_floors_earlier_times_to_zero() {
        assert_eq!(epoch_ms(UNIX_EPOCH + Duration::from_millis(1_500)), 1_500);
        assert_eq!(epoch_ms(UNIX_EPOCH - Duration::from_secs(1)), 0);
        assert!(now() >= epoch_ms(SystemTime::now()) - 1_000);
    }
}

