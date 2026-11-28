//! Corporate event markers on the drawn chart: where they appear, what hides them, and that they
//! never reach the price scale or differ in a picture.

use super::canvas_tests::{Drawn, Harness, gather};
use super::snapshot_tests::{dumped, settled};
use super::*;
use crate::format::days_from_civil;
use crate::model::ChartCanvas;
use degenview_fundamentals::{CorporateActions, Day, Dividend, Payment, Split};

const DAY_MS: i64 = 86_400_000;

/// Weekday bars from Monday 1 January 2024, stamped at New York midnight (05:00 UTC).
fn weekdays(count: usize) -> Vec<Kline> {
    (days_from_civil(2024, 1, 1)..)
        .filter(|day| (day + 3).rem_euclid(7) < 5)
        .take(count)
        .enumerate()
        .map(|(index, day)| {
            let close = 100.0 + (index % 7) as f64;
            Kline {
                open_time: day * DAY_MS + 5 * 3_600_000,
                close_time: (day + 1) * DAY_MS,
                open: close - 1.0,
                high: close + 2.0,
                low: close - 2.0,
                close,
                volume: 10.0,
            }
        })
        .collect()
}

fn on(candle: &Kline, days_later: i32) -> Day {
    Day::from_unix_ms(candle.open_time).plus(days_later)
}

fn dividend(day: Day) -> Dividend {
    Dividend {
        id: format!("d{day}"),
        ex_date: day,
        record_date: None,
        payable_date: None,
        payment: Payment::Cash {
            amount: 0.25,
            currency: Some("USD".into()),
            special: false,
            character: Default::default(),
        },
    }
}

fn split(day: Day) -> Split {
    Split {
        id: format!("s{day}"),
        ex_date: day,
        record_date: None,
        payable_date: None,
        old_shares: 1.0,
        new_shares: 4.0,
    }
}

/// A daily stock chart with a dividend on a bar in view, a split on another, and a dividend
/// announced three days past the newest bar.
fn stock(canvas: ChartCanvas) -> (Harness, CorporateActions) {
    let mut harness = Harness::new(canvas);
    harness.source = DataSource::Alpaca;
    harness.card.set_timeframe(Timeframe::DAY_1);
    harness.candles = weekdays(300);
    let bars = &harness.candles;
    let actions = CorporateActions {
        dividends: vec![dividend(on(&bars[270], 0)), dividend(on(&bars[299], 3))],
        splits: vec![split(on(&bars[285], 0))],
    };
    (harness, actions)
}

fn shapes_of(harness: &mut Harness) -> (Drawn, Rect) {
    let (shapes, rect) = settled(harness);
    (gather(&shapes), rect)
}

fn letters(drawn: &Drawn, letter: &str) -> Vec<Pos2> {
    drawn
        .texts
        .iter()
        .filter(|(_, text, _)| text == letter)
        .map(|(at, _, _)| *at)
        .collect()
}

/// The labels of the price axis.
fn prices(drawn: &Drawn) -> Vec<String> {
    drawn
        .texts
        .iter()
        .map(|(_, text, _)| text.clone())
        .filter(|text| text.contains('.'))
        .collect()
}

#[test]
fn markers_sit_at_the_foot_of_the_plot_without_moving_the_prices() {
    let (mut harness, actions) = stock(ChartCanvas::default());
    let (plain, rect) = shapes_of(&mut harness);
    assert!(letters(&plain, "D").is_empty());

    harness.card.set_corporate_actions(Some(Arc::new(actions)));
    let (marked, _) = shapes_of(&mut harness);
    let (dividends, splits) = (letters(&marked, "D"), letters(&marked, "S"));
    assert_eq!((dividends.len(), splits.len()), (2, 1));
    assert!(dividends[0].x < splits[0].x && splits[0].x < dividends[1].x);
    for at in dividends.iter().chain(&splits) {
        assert!(
            at.y > rect.bottom() - 90.0 && at.y < rect.bottom(),
            "{at:?}"
        );
    }
    assert_eq!(prices(&marked), prices(&plain));
}

#[test]
fn a_replay_shows_nothing_it_has_not_reached() {
    let (mut harness, actions) = stock(ChartCanvas::default());
    harness.card.set_corporate_actions(Some(Arc::new(actions)));
    harness.candles.truncate(280);
    harness
        .card
        .set_series_cutoff(Some(harness.candles[279].open_time));
    let (drawn, _) = shapes_of(&mut harness);
    assert_eq!(letters(&drawn, "D").len(), 1);
    assert!(letters(&drawn, "S").is_empty());
}

#[test]
fn a_kind_switched_off_is_not_marked() {
    let mut canvas = ChartCanvas::default();
    canvas.events.dividends = false;
    let (mut harness, actions) = stock(canvas);
    harness.card.set_corporate_actions(Some(Arc::new(actions)));
    let (drawn, _) = shapes_of(&mut harness);
    assert!(letters(&drawn, "D").is_empty());
    assert_eq!(letters(&drawn, "S").len(), 1);
}

#[test]
fn a_picture_of_the_chart_has_the_markers() {
    let (mut harness, actions) = stock(ChartCanvas::default());
    harness.card.set_corporate_actions(Some(Arc::new(actions)));
    let (live, rect) = settled(&mut harness);
    let picture = dumped(&super::snapshot_tests::snapshot_shapes(
        &harness, rect, false,
    ));
    for marker in ["Text \"D\"", "Text \"S\""] {
        let count = |dump: &[String]| dump.iter().filter(|line| line.contains(marker)).count();
        assert_eq!(count(&picture), count(&dumped(&live)), "{marker}");
        assert!(count(&picture) > 0, "{marker}");
    }
}
