use super::*;
use degenview_market_core::Timeframe;
use degenview_market_core::calendar::days_from_civil;
use degenview_market_core::market::bucket::Grid;

const HOUR_MS: i64 = 3_600_000;

fn day(text: &str) -> Day {
    text.parse().expect(text)
}

/// A bar opening at `hour:30`-style New York wall time `ms_of_day` of `date`.
fn candle(date: (i64, i64, i64), ms_of_day: i64) -> Kline {
    let midnight = days_from_civil(date.0, date.1, date.2) * DAY_MS;
    // US daylight time throughout these fixtures (August 2024).
    let open_time = midnight + 4 * HOUR_MS + ms_of_day;
    Kline {
        open_time,
        close_time: open_time + HOUR_MS,
        open: 1.0,
        high: 1.0,
        low: 1.0,
        close: 1.0,
        volume: 0.0,
    }
}

fn calendar(timeframe: Timeframe) -> Calendar {
    Calendar {
        grid: Grid::UsEquities,
        timeframe,
    }
}

/// Wed 7, Thu 8, Fri 9, Mon 12 August 2024.
fn daily() -> Vec<Kline> {
    [7, 8, 9, 12]
        .map(|date| candle((2024, 8, date), 0))
        .to_vec()
}

#[test]
fn a_daily_bar_takes_its_own_date_and_a_closed_day_moves_to_the_next_session() {
    let bars = daily();
    let days = calendar(Timeframe::DAY_1);
    assert_eq!(bar_of(day("2024-08-09"), &bars, days, true), Some(2));
    assert_eq!(bar_of(day("2024-08-10"), &bars, days, true), Some(3));
    assert_eq!(bar_of(day("2024-08-12"), &bars, days, true), Some(3));
}

#[test]
fn a_date_before_the_oldest_bar_is_nowhere() {
    let bars = daily();
    let days = calendar(Timeframe::DAY_1);
    assert_eq!(bar_of(day("2024-08-06"), &bars, days, true), None);
}

#[test]
fn a_later_date_gets_the_slot_its_bar_will_open_in_past_the_weekend() {
    let bars = daily();
    let days = calendar(Timeframe::DAY_1);
    // Tue 13 is one bar after Mon 12; Mon 19 is five (13, 14, 15, 16, 19).
    assert_eq!(bar_of(day("2024-08-13"), &bars, days, true), Some(4));
    assert_eq!(bar_of(day("2024-08-19"), &bars, days, true), Some(8));
    assert_eq!(bar_of(day("2024-08-17"), &bars, days, true), Some(8));
    assert_eq!(bar_of(day("2024-08-13"), &bars, days, false), None);
}

#[test]
fn an_intraday_date_takes_the_first_bar_of_its_session() {
    let open = 9 * HOUR_MS + HOUR_MS / 2;
    let bars = vec![
        candle((2024, 8, 8), open),
        candle((2024, 8, 8), open + HOUR_MS),
        candle((2024, 8, 9), open),
        candle((2024, 8, 9), open + HOUR_MS),
    ];
    let hours = calendar(Timeframe::HOUR_1);
    assert_eq!(bar_of(day("2024-08-09"), &bars, hours, true), Some(2));
    assert_eq!(bar_of(day("2024-08-08"), &bars, hours, true), Some(0));
    // Mon 12 opens after the five bars left of Fri 9.
    assert_eq!(bar_of(day("2024-08-12"), &bars, hours, true), Some(9));
}

#[test]
fn a_weekly_bar_takes_every_date_of_its_week() {
    let bars = vec![candle((2024, 7, 29), 0), candle((2024, 8, 5), 0)];
    let weeks = calendar(Timeframe::WEEK_1);
    assert_eq!(bar_of(day("2024-08-01"), &bars, weeks, true), Some(0));
    assert_eq!(bar_of(day("2024-08-09"), &bars, weeks, true), Some(1));
    assert_eq!(bar_of(day("2024-08-12"), &bars, weeks, true), Some(2));
    assert_eq!(bar_of(day("2024-07-26"), &bars, weeks, true), None);
}

fn event(kind: EventKind, day_number: i32, index: usize) -> EventRef {
    EventRef {
        kind,
        day: Day::from_epoch_days(day_number),
        after_close: false,
        index,
    }
}

#[test]
fn close_events_of_a_kind_share_a_marker_and_other_kinds_stack_over_it() {
    use EventKind::{Dividend, Split};
    let markers = arrange(
        vec![
            (100.0, event(Split, 2, 0)),
            (100.0, event(Dividend, 1, 0)),
            (106.0, event(Dividend, 2, 1)),
            (300.0, event(Dividend, 3, 2)),
        ],
        16.0,
    );
    let shape: Vec<(EventKind, f32, usize, usize)> = markers
        .iter()
        .map(|m| (m.kind, m.x, m.row, m.events.len()))
        .collect();
    assert_eq!(
        shape,
        [
            (Dividend, 106.0, 0, 2),
            (Dividend, 300.0, 0, 1),
            (Split, 100.0, 1, 1),
        ]
    );
}

#[test]
fn a_run_of_close_events_still_yields_a_marker_every_width() {
    let placed = (0..10)
        .map(|n| (n as f32 * 5.0, event(EventKind::Dividend, n, n as usize)))
        .collect();
    let markers = arrange(placed, 16.0);
    assert_eq!(markers.len(), 3);
    assert_eq!(markers.iter().map(|m| m.events.len()).sum::<usize>(), 10);
}

#[test]
fn the_setting_picks_which_kinds_are_marked() {
    use degenview_fundamentals::{Dividend, Payment, Split};
    let actions = CorporateActions {
        dividends: vec![Dividend {
            id: "d".into(),
            ex_date: day("2024-08-09"),
            record_date: None,
            payable_date: None,
            payment: Payment::Stock {
                shares_per_share: 0.1,
            },
        }],
        splits: vec![Split {
            id: "s".into(),
            ex_date: day("2024-08-12"),
            record_date: None,
            payable_date: None,
            old_shares: 1.0,
            new_shares: 4.0,
        }],
    };
    let only_splits = EventMarkers {
        dividends: false,
        splits: true,
        earnings: false,
    };
    let kinds: Vec<EventKind> = events(Some(&actions), &[], only_splits)
        .iter()
        .map(|e| e.kind)
        .collect();
    assert_eq!(kinds, [EventKind::Split]);
    assert_eq!(
        events(Some(&actions), &[], EventMarkers::default()).len(),
        2
    );
}

#[test]
fn a_release_after_the_close_marks_the_next_session_only_on_bars_shorter_than_a_day() {
    let release = |utc_hour: i64| degenview_fundamentals::ResultsRelease {
        announcement: Some(degenview_fundamentals::Filing {
            accession: "a".into(),
            form: "8-K".into(),
            filed: day("2024-08-08"),
            period: None,
            accepted_ms: day("2024-08-08").midnight_utc_ms() + utc_hour * HOUR_MS,
            document: String::new(),
            description: String::new(),
            items: vec!["2.02".into()],
        }),
        report: None,
    };
    // 20:30 UTC is 16:30 in New York in August; 11:00 UTC is before the open.
    for (utc_hour, after_close, intraday) in [(21, true, "2024-08-09"), (11, false, "2024-08-08")] {
        let events = events(None, &[release(utc_hour)], EventMarkers::default());
        assert_eq!(events[0].day, day("2024-08-08"));
        assert_eq!(events[0].after_close, after_close);
        assert_eq!(
            marked_day(&events[0], calendar(Timeframe::HOUR_1)),
            day(intraday)
        );
        assert_eq!(
            marked_day(&events[0], calendar(Timeframe::DAY_1)),
            day("2024-08-08")
        );
    }
}

/// A folded length opens its bars at UTC midnight, which is the evening before in New York.
#[test]
fn a_quarter_end_event_stays_in_its_quarter_on_folded_bars() {
    let bar = |month| {
        let open_time = days_from_civil(2026, month, 1) * DAY_MS;
        Kline {
            open_time,
            ..candle((2026, month, 1), 0)
        }
    };
    let bars = [bar(1), bar(4)];
    let quarters = calendar(Timeframe::MONTH_3);
    assert_eq!(bar_of(day("2026-03-31"), &bars, quarters, true), Some(0));
    assert_eq!(bar_of(day("2026-04-01"), &bars, quarters, true), Some(1));
    // The same on the date the newest bar's period ends, and the day after.
    assert_eq!(bar_of(day("2026-06-30"), &bars, quarters, true), Some(1));
    assert_eq!(bar_of(day("2026-07-01"), &bars, quarters, true), Some(2));
}
