use crate::lang::{t, fill1, Key};

pub use crate::when::Zone;

pub fn offset(zone: Zone, secs: u64) -> Option<i32> {
    match zone {
        Zone::Utc => Some(0),
        Zone::System => crate::when::system_offset(secs as i64).map(|o| o as i32),
    }
}


#[derive(Clone, Copy, Debug)]
pub enum Rules {
    Utc,
    System,
    #[cfg(test)]
    Table(&'static [(i64, i32)], i32),
}

impl Rules {
    pub fn of(zone: Zone) -> Rules {
        match zone {
            Zone::Utc => Rules::Utc,
            Zone::System => Rules::System,
        }
    }

    fn off(self, secs: i64) -> i64 {
        match self {
            Rules::Utc => 0,
            Rules::System => crate::when::system_offset(secs).unwrap_or(0),
            #[cfg(test)]
            Rules::Table(changes, initial) => i64::from(changes.iter().rev().find(|(at, _)| *at <= secs).map_or(initial, |c| c.1)),
        }
    }

    pub fn wall(self, secs: i64) -> i64 {
        secs + self.off(secs)
    }

    pub fn moment(self, wall: i64) -> i64 {
        let guess = wall - self.off(wall);
        wall - self.off(guess)
    }

    pub fn day(self, secs: i64) -> (i64, u32, u32) {
        galeed_store::places::civil(self.wall(secs).div_euclid(86_400))
    }

    pub fn day_start(self, y: i64, m: u32, d: u32) -> Option<i64> {
        galeed_store::places::days_from_civil(y, m, d).map(|days| self.moment(days * 86_400))
    }

    pub fn day_bounds(self, day: &str) -> Option<(i64, i64)> {
        let (y, m, d) = galeed_ui::datepick::parse(day)?;
        let start = self.day_start(i64::from(y), m, d)?;
        let days = galeed_store::places::days_from_civil(i64::from(y), m, d)?;
        Some((start, self.moment((days + 1) * 86_400)))
    }
}

pub fn today(zone: Zone, now: u64) -> galeed_ui::datepick::Day {
    let (y, m, d) = Rules::of(zone).day(now as i64);
    (i32::try_from(y).unwrap_or(1970), m, d)
}

pub fn month_short(m: u32) -> &'static str {
    const MONTHS: [Key; 12] = [Key::MonthShort1, Key::MonthShort2, Key::MonthShort3, Key::MonthShort4, Key::MonthShort5, Key::MonthShort6, Key::MonthShort7, Key::MonthShort8, Key::MonthShort9, Key::MonthShort10, Key::MonthShort11, Key::MonthShort12];
    t(MONTHS[(m.clamp(1, 12) - 1) as usize])
}

pub fn day_first(zone: Zone, (y, m, d): galeed_ui::datepick::Day) -> Option<u64> {
    Rules::of(zone).day_start(i64::from(y), m, d).and_then(|s| u64::try_from(s).ok())
}

pub fn day_last(zone: Zone, day: galeed_ui::datepick::Day) -> Option<u64> {
    let (start, end) = Rules::of(zone).day_bounds(&galeed_ui::datepick::fmt(day))?;
    (end > start).then(|| u64::try_from(end - 1).ok()).flatten()
}

pub fn day_of(zone: Zone, secs: u64) -> galeed_ui::datepick::Day {
    today(zone, secs)
}

pub fn days_spanned(from: galeed_ui::datepick::Day, to: galeed_ui::datepick::Day) -> u64 {
    let n = |(y, m, d): galeed_ui::datepick::Day| galeed_store::places::days_from_civil(i64::from(y), m, d);
    match (n(from), n(to)) {
        (Some(a), Some(b)) if b >= a => (b - a + 1) as u64,
        _ => 0,
    }
}

pub fn days_until(from: galeed_ui::datepick::Day, to: galeed_ui::datepick::Day) -> u64 {
    days_spanned(from, to).saturating_sub(1)
}

pub fn days_say(n: u64) -> String {
    if n == 1 {
        t(Key::SpanOneDay).to_string()
    } else {
        fill1(Key::SpanDays, &n.to_string())
    }
}

pub fn block_words(day: galeed_ui::datepick::Day, this_year: i32) -> (String, String) {
    let (y, m, d) = day;
    let month = if y != this_year { crate::lang::fill2(Key::RefBlockYear, month_short(m), &format!("{:02}", y.rem_euclid(100))) } else { month_short(m).to_string() };
    (month, d.to_string())
}

pub fn day_text(zone: Zone, secs: u64) -> String {
    galeed_ui::datepick::fmt(day_of(zone, secs))
}

pub fn time_text(secs: u64, zone: Zone) -> String {
    let wall = Rules::of(zone).wall(secs as i64);
    let (y, m, d, h, mi, _) = crate::when::civil(wall.max(0) as u64);
    format!("{y:04}-{m:02}-{d:02} {h:02}:{mi:02}")
}

pub fn paper_text(secs: u64, zone: Zone) -> String {
    let suffix = match (zone, offset(zone, secs)) {
        (Zone::System, Some(off)) => {
            let sign = if off < 0 { '-' } else { '+' };
            let a = off.unsigned_abs();
            format!("UTC{sign}{:02}:{:02}", a / 3_600, a % 3_600 / 60)
        }
        _ => "UTC".to_string(),
    };
    format!("{} {suffix}", time_text(secs, zone))
}

pub fn iso_utc(secs: u64) -> String {
    let (y, m, d) = galeed_store::places::civil((secs / 86_400) as i64);
    let sod = secs % 86_400;
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", sod / 3_600, sod % 3_600 / 60, sod % 60)
}

pub const UNITS: [(&str, u64); 4] = [("time.unit.day", 86_400), ("time.unit.hour", 3_600), ("time.unit.minute", 60), ("time.unit.second", 1)];

pub fn duration_parts(secs: u64) -> Vec<(u64, &'static str)> {
    let mut left = secs;
    let mut out = Vec::new();
    for (key, n) in UNITS {
        let q = left / n;
        left %= n;
        if q > 0 || !out.is_empty() || n == 1 {
            out.push((q, key));
        }
    }
    out
}

pub fn duration_text(secs: u64) -> String {
    duration_parts(secs).into_iter().map(|(q, unit)| fill1(Key::of_said(unit).unwrap_or(Key::CheckTokenOther), &q.to_string())).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_terms_days_are_its_seconds_here_alone() {
        let (_turn, _) = crate::desk_port::bench::empty();
        let z = Zone::Utc;
        assert_eq!(day_first(z, (1970, 1, 2)), Some(86_400));
        assert_eq!(day_last(z, (1970, 1, 2)), Some(2 * 86_400 - 1));
        assert_eq!(day_of(z, 2 * 86_400 - 1), (1970, 1, 2));
        assert_eq!(days_spanned((2026, 9, 1), (2027, 8, 31)), 365);
        assert_eq!(days_spanned((2026, 11, 12), (2026, 11, 12)), 1);
        assert_eq!(days_spanned((2026, 11, 13), (2026, 11, 12)), 0);
        assert_eq!(days_until((2026, 11, 12), (2027, 2, 10)), 90);
        assert_eq!(day_first(z, (2026, 2, 30)), None, "日历上没有的那一天");
        crate::lang::set(crate::lang::Lang::Zh);
        assert_eq!(block_words((2027, 3, 13), 2026), ("27年3月".to_string(), "13".to_string()));
        assert_eq!(block_words((2026, 11, 5), 2026), ("11月".to_string(), "5".to_string()));
        assert_eq!(days_say(1), "1 天");
        assert_eq!(days_say(90), "90 天");
    }

    #[test]
    fn an_hour_or_minute_is_one_or_two_digits_within_range() {
        for (t, max, want) in [("0", 23, Some(0)), ("07", 23, Some(7)), ("7", 23, Some(7)), ("23", 23, Some(23)), (" 9 ", 59, Some(9)), ("59", 59, Some(59))] {
            assert_eq!(clock_part(t, max), want, "{t:?}");
        }
        for (t, max) in [("", 23), ("24", 23), ("60", 59), ("-1", 23), ("+1", 23), ("1 2", 23), ("12:30", 23), ("007", 59), ("１２", 23), ("x", 59)] {
            assert_eq!(clock_part(t, max), None, "{t:?}");
        }
    }

    #[test]
    fn a_picked_moment_round_trips_to_the_minute_and_bad_days_are_unread() {
        let m = |day: &str, hour: u32, minute: u32| Moment { day: day.to_string(), hour, minute };
        for t in [0u64, 1_790_000_040 / 60 * 60, 951_782_400] {
            assert_eq!(secs_of(Zone::Utc, &moment_of(Zone::Utc, t)), Some(t));
        }
        assert_eq!(moment_of(Zone::Utc, 1_790_000_000), m("2026-09-21", 14, 13), "秒数舍去");
        assert_eq!(secs_of(Zone::Utc, &m("2025-02-29", 0, 0)), None, "非闰年没有 2 月 29 日");
        assert_eq!(secs_of(Zone::Utc, &m("2024-02-29", 23, 59)), Some(1_709_251_140), "闰日、末一分");
        assert_eq!(secs_of(Zone::Utc, &m("2026-13-01", 0, 0)), None);
        assert_eq!(secs_of(Zone::Utc, &m("2026-01-01", 24, 0)), None);
        assert_eq!(secs_of(Zone::Utc, &m("2026-01-01", 0, 60)), None);
        assert_eq!(secs_of(Zone::Utc, &m("", 9, 0)), None, "未选日即无时刻");
    }

    #[test]
    fn civil_dates_are_the_calendar_ones() {
        let civil = galeed_store::places::civil;
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(19_723), (2024, 1, 1));
        assert_eq!(civil(11_016), (2000, 2, 29), "闰日");
        assert_eq!(time_text(1_790_000_000, Zone::Utc), "2026-09-21 14:13");
        assert_eq!(paper_text(1_790_000_000, Zone::Utc), "2026-09-21 14:13 UTC");
    }

    #[test]
    fn a_moment_on_the_window_is_the_familys_writing_to_the_minute() {
        crate::when::set(Zone::Utc);
        for secs in [0u64, 951_782_400, 1_790_000_000, 1_790_884_799] {
            let family = crate::when::when(secs);
            assert_eq!(time_text(secs, crate::when::zone()), family[..16], "{secs}");
            assert!(!time_text(secs, Zone::System).contains("UTC"), "no zone after a moment on the window");
        }
        assert!(paper_text(1_790_000_000, Zone::System).starts_with("2026-09-2") && paper_text(1_790_000_000, Zone::System).contains(" UTC"), "paper says its zone");
    }

    #[test]
    fn durations_start_at_the_first_nonzero_unit() {
        let keys = |s: u64| duration_parts(s).into_iter().map(|(q, k)| (q, k)).collect::<Vec<_>>();
        assert_eq!(keys(0), vec![(0, "time.unit.second")]);
        assert_eq!(keys(2 * 3_600 + 4 * 60), vec![(2, "time.unit.hour"), (4, "time.unit.minute"), (0, "time.unit.second")]);
        assert_eq!(keys(86_400 + 1), vec![(1, "time.unit.day"), (0, "time.unit.hour"), (0, "time.unit.minute"), (1, "time.unit.second")]);
    }

    const EAST8: Rules = Rules::Table(&[], 8 * 3_600);

    const CET: Rules = Rules::Table(&[(1_774_746_000, 7_200), (1_792_890_000, 3_600)], 3_600);

    fn shown(rules: Rules, secs: i64) -> String {
        let (y, m, d) = rules.day(secs);
        format!("{y:04}-{m:02}-{d:02}")
    }

    #[test]
    fn a_row_is_filtered_by_the_day_it_shows_in_east_eight_and_in_utc() {
        let (utc, east) = (Rules::Utc, EAST8);
        let t = 1_790_884_800u64;
        assert_eq!((shown(utc, t as i64), shown(east, t as i64)), ("2026-10-01".to_string(), "2026-10-02".to_string()));
        assert!(crate::when::within_in(Zone::Utc, Some(t), "2026-10-01", "2026-10-01"), "the day shown filters it in");
        assert!(!crate::when::within_in(Zone::Utc, Some(t), "2026-10-02", "2026-10-02"), "another day does not");
        for rules in [utc, east] {
            let (a, b) = rules.day_bounds(&shown(rules, t as i64)).expect("a day");
            assert!(a <= t as i64 && (t as i64) < b, "the shown day's [start, end) holds it");
        }
        assert_eq!(east.day_bounds("2026-10-02"), Some((1_790_870_400, 1_790_870_400 + 86_400)));
        assert_eq!(shown(east, 1_790_870_399), "2026-10-01");
        assert_eq!(utc.day_bounds("2026-10-02"), Some((1_790_899_200, 1_790_985_600)));
        for rules in [utc, east] {
            for h in 0..72 {
                let at = 1_790_812_800 + h * 3_600;
                let day = shown(rules, at);
                let (a, b) = rules.day_bounds(&day).expect("a day");
                assert!(a <= at && at < b);
            }
        }
        for h in 0..72 {
            let at = 1_790_812_800u64 + h * 3_600;
            let day = shown(utc, at as i64);
            assert!(crate::when::within_in(Zone::Utc, Some(at), &day, &day));
        }
    }

    #[test]
    fn a_date_range_holds_both_ends_and_drops_the_unanchored() {
        let w = |at: Option<u64>, from: &str, to: &str| crate::when::within_in(Zone::Utc, at, from, to);
        let t = 1_699_963_200u64;
        assert!(w(None, "", ""));
        assert!(w(Some(t), "2023-11-14", "2023-11-14"));
        assert!(w(Some(t), "", "2023-11-14"));
        assert!(!w(Some(t), "2023-11-15", ""));
        assert!(!w(Some(t), "", "2023-11-13"));
        assert!(!w(None, "2023-01-01", ""));
        assert!(!w(None, "", "2023-01-01"));
    }

    #[test]
    fn a_picked_moment_is_read_at_the_offset_in_force_at_that_moment() {
        assert_eq!(secs_in(CET, &Moment { day: "2026-03-29".into(), hour: 1, minute: 30 }), Some(1_774_744_200));
        for t in [1_774_746_000u64 - 3_600, 1_774_746_000 + 3_600, 1_792_890_000 - 7_200, 1_792_890_000 + 3_600] {
            let m = moment_in(CET, t);
            assert_eq!(secs_in(CET, &m), Some(t), "{m:?}");
        }
    }

    #[test]
    fn following_the_system_takes_the_familys_offset() {
        let t = 1_790_000_000u64;
        match crate::when::system_offset(t as i64) {
            Some(o) => assert_eq!(offset(Zone::System, t), Some(o as i32)),
            None => assert_eq!(offset(Zone::System, t), None),
        }
        assert_eq!(offset(Zone::Utc, t), Some(0));
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moment {
    pub day: String,
    pub hour: u32,
    pub minute: u32,
}

pub const MOMENT_UNREAD: &str = "?";

pub fn clock_part(text: &str, max: u32) -> Option<u32> {
    let t = text.trim();
    if t.is_empty() || t.len() > 2 || !t.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    t.parse::<u32>().ok().filter(|n| *n <= max)
}

pub fn secs_of(zone: Zone, m: &Moment) -> Option<u64> {
    secs_in(Rules::of(zone), m)
}

fn secs_in(rules: Rules, m: &Moment) -> Option<u64> {
    if m.hour > 23 || m.minute > 59 {
        return None;
    }
    let (y, mo, d) = galeed_ui::datepick::parse(m.day.trim())?;
    let days = galeed_store::places::days_from_civil(i64::from(y), mo, d)?;
    u64::try_from(rules.moment(days * 86_400 + i64::from(m.hour) * 3_600 + i64::from(m.minute) * 60)).ok()
}

pub fn moment_of(zone: Zone, secs: u64) -> Moment {
    moment_in(Rules::of(zone), secs)
}

fn moment_in(rules: Rules, secs: u64) -> Moment {
    let wall = rules.wall(secs as i64);
    let (y, m, d) = galeed_store::places::civil(wall.div_euclid(86_400));
    let sod = wall.rem_euclid(86_400);
    Moment { day: galeed_ui::datepick::fmt((i32::try_from(y).unwrap_or(1970), m, d)), hour: (sod / 3_600) as u32, minute: (sod % 3_600 / 60) as u32 }
}
