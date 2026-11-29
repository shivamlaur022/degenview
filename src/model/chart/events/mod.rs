//! Where corporate events sit on a chart: which bar an event's date falls on, and how markers
//! that would overlap share a place. Prices play no part: markers never move a scale.

#[cfg(test)]
mod tests;
pub mod text;

use crate::model::Kline;
use crate::model::chart::synthetic::SyntheticBar;
use crate::model::market::bucket::Calendar;
use crate::model::market::session;
use degenview_fundamentals::{CorporateActions, Day};
use serde::{Deserialize, Serialize};

const DAY_MS: i64 = 86_400_000;

/// Which events a chart marks. Data availability does not depend on it.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct EventMarkers {
    pub dividends: bool,
    pub splits: bool,
}

impl Default for EventMarkers {
    fn default() -> Self {
        Self {
            dividends: true,
            splits: true,
        }
    }
}

impl EventMarkers {
    pub fn any(self) -> bool {
        self.dividends || self.splits
    }

    pub fn shows(self, kind: EventKind) -> bool {
        match kind {
            EventKind::Dividend => self.dividends,
            EventKind::Split => self.splits,
        }
    }
}

/// The kinds of event, in the order markers of one bar stack from the bottom.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum EventKind {
    Dividend,
    Split,
}

/// One event of a security: its kind, its date and its place in the list of its kind.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct EventRef {
    pub kind: EventKind,
    pub day: Day,
    pub index: usize,
}

/// The events `shown` asks for, oldest first within each kind.
pub fn events(actions: &CorporateActions, shown: EventMarkers) -> Vec<EventRef> {
    let dividends = actions
        .dividends
        .iter()
        .enumerate()
        .map(|(index, event)| EventRef {
            kind: EventKind::Dividend,
            day: event.ex_date,
            index,
        });
    let splits = actions
        .splits
        .iter()
        .enumerate()
        .map(|(index, event)| EventRef {
            kind: EventKind::Split,
            day: event.ex_date,
            index,
        });
    dividends
        .chain(splits)
        .filter(|event| shown.shows(event.kind))
        .collect()
}

/// The bar, counted from the first of `candles`, that an event dated `day` (a New York date)
/// belongs to. A bar of a day or less takes the first one that trades on or after the date, so a
/// weekend or holiday date moves to the next session; a longer bar takes the one whose period
/// holds the date.
///
/// A date after the newest bar gets the slot its bar will open in, counted by `calendar`, which
/// is `candles.len()` or more; `None` there when `future` is off. A date before the oldest bar
/// is nowhere.
pub fn bar_of(day: Day, candles: &[Kline], calendar: Calendar, future: bool) -> Option<usize> {
    let day = i64::from(day.epoch_days());
    let last = candles.last()?;
    let local = |candle: &Kline| session::local_day(candle.open_time);
    if calendar.timeframe.nominal_ms() > DAY_MS {
        let after = candles.partition_point(|candle| local(candle) <= day);
        if after == 0 {
            return None;
        }
        let ends = session::local_day(calendar.after(last.open_time, 1.0));
        if after < candles.len() || day < ends {
            return Some(after - 1);
        }
    } else {
        let at = candles.partition_point(|candle| local(candle) < day);
        if at == 0 && local(&candles[0]) > day {
            return None;
        }
        if at < candles.len() {
            return Some(at);
        }
    }
    if !future {
        return None;
    }
    // The session's open lies inside the date's bar at every length; a weekend counts as the
    // next weekday.
    let steps = calendar
        .steps(last.open_time, session::open_ms(day))
        .floor()
        .max(1.0);
    Some(candles.len() - 1 + steps as usize)
}

/// The constructed bar (Renko, Kagi and the like) that the market candle `source` went into.
pub fn constructed_bar_of(source: usize, bars: &[SyntheticBar]) -> Option<usize> {
    let at = bars.partition_point(|bar| bar.last_source < source);
    (at < bars.len()).then_some(at)
}

/// Which marker is meant, across frames: its kind and its newest event's date.
pub type MarkerKey = (EventKind, Day);

/// A marker to draw: one kind at one place, holding every event that landed there.
#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    pub kind: EventKind,
    /// Horizontal centre, in points.
    pub x: f32,
    /// 0 sits lowest; markers that would cover one another stack.
    pub row: usize,
    /// Oldest first.
    pub events: Vec<EventRef>,
}

impl Marker {
    pub fn key(&self) -> Option<MarkerKey> {
        self.events.last().map(|event| (self.kind, event.day))
    }
}

/// Lays out events at their horizontal positions with markers `width` points wide. Events of one
/// kind closer than that share a marker, at the newest one's place; markers of different kinds
/// that would cover one another are stacked.
pub fn arrange(mut placed: Vec<(f32, EventRef)>, width: f32) -> Vec<Marker> {
    placed.sort_by_key(|(_, event)| (event.kind, event.day, event.index));
    let mut markers: Vec<Marker> = Vec::new();
    // The left edge of the cluster being built: it does not creep with its members, so a long
    // run of close events still yields a marker every `width`.
    let mut opened_at = f32::NEG_INFINITY;
    for (x, event) in placed {
        match markers.last_mut() {
            Some(marker) if marker.kind == event.kind && x - opened_at < width => {
                marker.x = x;
                marker.events.push(event);
            }
            _ => {
                opened_at = x;
                markers.push(Marker {
                    kind: event.kind,
                    x,
                    row: 0,
                    events: vec![event],
                });
            }
        }
    }
    // Kinds are in stacking order, so each marker only has to clear the ones before it.
    for at in 1..markers.len() {
        let (below, rest) = markers.split_at_mut(at);
        let marker = &mut rest[0];
        while below
            .iter()
            .any(|other| other.row == marker.row && (other.x - marker.x).abs() < width)
        {
            marker.row += 1;
        }
    }
    markers
}
