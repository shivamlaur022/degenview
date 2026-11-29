//! The bars a series can have, counted past the data it holds: where the bar a number of steps
//! before or after another one opens. On a market with closing hours the nights and weekends are
//! not bars. Holidays are not known here and count as weekdays.

use super::{
    DAY_MS, DAYS_BEFORE_FIRST_MONDAY, Grid, bucket_start_ms, first_monday, month_index,
    month_start_ms,
};
use crate::format::civil_from_days;
use crate::model::market::session;
use crate::model::{TimeUnit, Timeframe};

/// The grid a series' bars are cut on and their length.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Calendar {
    pub grid: Grid,
    pub timeframe: Timeframe,
}

impl Calendar {
    /// Bars from the one that opens at `from` to the moment `to`: a whole number where `to` is a
    /// bar's open, negative before `from`.
    pub fn steps(self, from: i64, to: i64) -> f64 {
        let phase = self.phase(from);
        self.position(to - phase) - self.position(from - phase)
    }

    /// The moment `steps` bars after (before, if negative) the bar that opens at `from`.
    pub fn after(self, from: i64, steps: f64) -> i64 {
        let phase = self.phase(from);
        self.moment(self.position(from - phase) + steps) + phase
    }

    /// How far a series' bars open from the grid's own buckets: a provider may stamp a daily bar
    /// at the hour its session opens.
    fn phase(self, open: i64) -> i64 {
        open - self.grid.bucket_start_ms(self.timeframe, open)
    }

    fn stock(self) -> bool {
        self.grid == Grid::UsEquities
    }

    /// Bars a trading day holds, for an intraday length.
    fn bars_per_day(self) -> i64 {
        let span = if self.stock() {
            session::CLOSE_MS - session::OPEN_MS
        } else {
            DAY_MS
        };
        let length = self.timeframe.nominal_ms();
        (span + length - 1) / length
    }

    /// `t` as a number of bars from a fixed origin, whole at a bar's open.
    fn position(self, t: i64) -> f64 {
        let length = self.timeframe.nominal_ms();
        match self.timeframe.unit() {
            TimeUnit::Second | TimeUnit::Minute | TimeUnit::Hour => {
                let per_day = self.bars_per_day();
                let (days, within) = if self.stock() {
                    let day = session::local_day(t);
                    let within = if session::is_weekday(day) {
                        ((t - session::open_ms(day)) as f64 / length as f64)
                            .clamp(0.0, per_day as f64)
                    } else {
                        0.0
                    };
                    (weekdays_before(day), within)
                } else {
                    let day = t.div_euclid(DAY_MS);
                    (day, (t - day * DAY_MS) as f64 / length as f64)
                };
                (days * per_day) as f64 + within
            }
            TimeUnit::Day if self.stock() => {
                let count = i64::from(self.timeframe.count());
                let bucket = t.div_euclid(count * DAY_MS);
                let within = if trades(bucket, count) {
                    (t - bucket * count * DAY_MS) as f64 / (count * DAY_MS) as f64
                } else {
                    0.0
                };
                traded_before(bucket, count) as f64 + within
            }
            // Months are counted from January and start again each year.
            TimeUnit::Month => {
                let count = i64::from(self.timeframe.count());
                let start = bucket_start_ms(self.timeframe, t);
                let next = self.grid.next_bucket_start_ms(self.timeframe, start);
                let month = month_index(start.div_euclid(DAY_MS));
                let per_year = (12 + count - 1) / count;
                let index = month.div_euclid(12) * per_year + month.rem_euclid(12) / count;
                index as f64 + (t - start) as f64 / (next - start).max(1) as f64
            }
            TimeUnit::Day => t as f64 / length as f64,
            // Weeks are counted from each year's first Monday.
            TimeUnit::Week => {
                let count = i64::from(self.timeframe.count());
                let start = bucket_start_ms(self.timeframe, t);
                let next = self.grid.next_bucket_start_ms(self.timeframe, start);
                let day = start.div_euclid(DAY_MS);
                let year = civil_from_days(day).0;
                let index = weeks_before(year, count) + (day - first_monday(year)) / (count * 7);
                index as f64 + (t - start) as f64 / (next - start).max(1) as f64
            }
        }
    }

    /// The inverse of `position`.
    fn moment(self, position: f64) -> i64 {
        let length = self.timeframe.nominal_ms();
        match self.timeframe.unit() {
            TimeUnit::Second | TimeUnit::Minute | TimeUnit::Hour => {
                let per_day = self.bars_per_day() as f64;
                let days = (position / per_day).floor();
                let within = ((position - days * per_day) * length as f64).round() as i64;
                let days = days as i64;
                if self.stock() {
                    session::open_ms(nth_weekday(days)) + within
                } else {
                    days * DAY_MS + within
                }
            }
            TimeUnit::Day if self.stock() => {
                let count = i64::from(self.timeframe.count());
                let index = position.floor();
                nth_traded(index as i64, count) * count * DAY_MS
                    + ((position - index) * (count * DAY_MS) as f64).round() as i64
            }
            TimeUnit::Month => {
                let count = i64::from(self.timeframe.count());
                let per_year = (12 + count - 1) / count;
                let index = position.floor() as i64;
                let month = index.div_euclid(per_year) * 12 + index.rem_euclid(per_year) * count;
                let start = month_start_ms(month);
                let next = self.grid.next_bucket_start_ms(self.timeframe, start);
                start + ((position - index as f64) * (next - start) as f64).round() as i64
            }
            TimeUnit::Day => (position * length as f64).round() as i64,
            TimeUnit::Week => {
                let count = i64::from(self.timeframe.count());
                let index = position.floor() as i64;
                let (mut year, mut rest) = (1970, index);
                while rest < 0 {
                    year -= 1;
                    rest += weeks_in(year, count);
                }
                while rest >= weeks_in(year, count) {
                    rest -= weeks_in(year, count);
                    year += 1;
                }
                let start = (first_monday(year) + rest * count * 7) * DAY_MS;
                let next = self.grid.next_bucket_start_ms(self.timeframe, start);
                start + ((position - index as f64) * (next - start) as f64).round() as i64
            }
        }
    }
}

/// Weekdays from a fixed Monday up to `day` (days since the epoch), `day` not counted.
fn weekdays_before(day: i64) -> i64 {
    let since_monday = day + DAYS_BEFORE_FIRST_MONDAY;
    since_monday.div_euclid(7) * 5 + since_monday.rem_euclid(7).min(5)
}

/// The weekday that has `index` weekdays before it.
fn nth_weekday(index: i64) -> i64 {
    index.div_euclid(5) * 7 + index.rem_euclid(5) - DAYS_BEFORE_FIRST_MONDAY
}

/// Whether a stock trades on any day of bucket `bucket`, `count` days long: a bucket that holds
/// only a weekend has no bar.
fn trades(bucket: i64, count: i64) -> bool {
    (0..count).any(|day| session::is_weekday(bucket * count + day))
}

/// How the buckets repeat against the week: every seven of them span whole weeks.
const CYCLE: i64 = 7;

/// Buckets with a bar from the first bucket up to `bucket`, not counted.
fn traded_before(bucket: i64, count: i64) -> i64 {
    let per_cycle = (0..CYCLE).filter(|&b| trades(b, count)).count() as i64;
    let cycle = bucket.div_euclid(CYCLE);
    let within = (cycle * CYCLE..bucket)
        .filter(|&b| trades(b, count))
        .count() as i64;
    cycle * per_cycle + within
}

/// The bucket with a bar that has `index` of them before it.
fn nth_traded(index: i64, count: i64) -> i64 {
    let per_cycle = (0..CYCLE).filter(|&b| trades(b, count)).count() as i64;
    let first = index.div_euclid(per_cycle) * CYCLE;
    (first..first + CYCLE)
        .filter(|&b| trades(b, count))
        .nth(index.rem_euclid(per_cycle) as usize)
        .unwrap_or(first)
}

/// Bars of `count` weeks that `year` holds, the last one cut short.
fn weeks_in(year: i64, count: i64) -> i64 {
    let weeks = (first_monday(year + 1) - first_monday(year)) / 7;
    (weeks + count - 1) / count
}

/// Bars of `count` weeks from 1970 up to `year`, negative before it.
fn weeks_before(year: i64, count: i64) -> i64 {
    if year >= 1970 {
        (1970..year).map(|y| weeks_in(y, count)).sum()
    } else {
        -(year..1970).map(|y| weeks_in(y, count)).sum::<i64>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::days_from_civil;

    const HOUR: i64 = 3_600_000;

    fn utc(year: i64, month: i64, day: i64, hour: i64, minute: i64) -> i64 {
        days_from_civil(year, month, day) * DAY_MS + hour * HOUR + minute * 60_000
    }

    fn calendar(grid: Grid, timeframe: Timeframe) -> Calendar {
        Calendar { grid, timeframe }
    }

    #[test]
    fn a_market_that_never_closes_steps_by_its_length() {
        let hourly = calendar(Grid::Utc, Timeframe::HOUR_1);
        let from = utc(2026, 11, 27, 23, 0);
        assert_eq!(hourly.after(from, 3.0), from + 3 * HOUR);
        assert_eq!(hourly.after(from, -30.0), from - 30 * HOUR);
        assert_eq!(hourly.steps(from, from + 3 * HOUR), 3.0);
        assert_eq!(hourly.steps(from, from + HOUR / 2), 0.5);
    }

    #[test]
    fn a_stocks_next_bar_after_the_close_is_the_next_session() {
        let half_hours = calendar(Grid::UsEquities, Timeframe::MINUTE_30);
        // Friday 2026-11-27, the 15:30 New York bar (20:30 UTC); Monday opens 14:30 UTC.
        let last = utc(2026, 11, 27, 20, 30);
        let monday = utc(2026, 11, 30, 14, 30);
        assert_eq!(half_hours.after(last, 1.0), monday);
        assert_eq!(half_hours.after(monday, -1.0), last);
        assert_eq!(half_hours.steps(last, monday), 1.0);
        // Thirteen half hours a session.
        assert_eq!(half_hours.after(monday, 13.0), utc(2026, 12, 1, 14, 30));
        // A moment in the night is where the next session starts.
        assert_eq!(half_hours.steps(last, utc(2026, 11, 29, 3, 0)), 1.0);
    }

    #[test]
    fn a_stocks_hours_follow_daylight_saving_time() {
        let hourly = calendar(Grid::UsEquities, Timeframe::HOUR_1);
        // The week of 2026-10-26 opens at 13:30 UTC, the week after (New York back on standard
        // time since 11-01) at 14:30.
        let friday_last = utc(2026, 10, 30, 19, 30);
        assert_eq!(hourly.after(friday_last, 1.0), utc(2026, 11, 2, 14, 30));
    }

    #[test]
    fn a_stocks_days_skip_the_weekend_and_keep_their_hour() {
        let daily = calendar(Grid::UsEquities, Timeframe::DAY_1);
        let friday = utc(2026, 11, 27, 5, 0);
        assert_eq!(daily.after(friday, 1.0), utc(2026, 11, 30, 5, 0));
        assert_eq!(daily.after(friday, 6.0), utc(2026, 12, 7, 5, 0));
        assert_eq!(daily.steps(friday, utc(2026, 12, 7, 5, 0)), 6.0);
    }

    #[test]
    fn weeks_and_months_follow_the_calendar() {
        let weekly = calendar(Grid::Utc, Timeframe::WEEK_1);
        let monday = utc(2026, 11, 23, 0, 0);
        assert_eq!(weekly.after(monday, 2.0), utc(2026, 12, 7, 0, 0));
        let monthly = calendar(Grid::Utc, Timeframe::MONTH_1);
        let november = utc(2026, 11, 1, 0, 0);
        assert_eq!(monthly.after(november, 3.0), utc(2027, 2, 1, 0, 0));
        assert_eq!(monthly.steps(november, utc(2027, 2, 1, 0, 0)), 3.0);
        let quarterly = calendar(Grid::Utc, Timeframe::MONTH_3);
        let october = utc(2026, 10, 1, 0, 0);
        assert_eq!(quarterly.after(october, 1.0), utc(2027, 1, 1, 0, 0));
        assert_eq!(quarterly.after(october, -3.0), utc(2026, 1, 1, 0, 0));
    }

    fn timeframe(count: u16, unit: TimeUnit) -> Timeframe {
        Timeframe::new(count, unit).expect("a timeframe")
    }

    /// The grid's own buckets are the truth: counting bars must land on them, across the year
    /// ends where a count of weeks or months starts again.
    #[test]
    fn counting_forward_and_back_lands_on_the_grids_buckets() {
        for tf in [
            timeframe(1, TimeUnit::Week),
            timeframe(2, TimeUnit::Week),
            timeframe(3, TimeUnit::Week),
            timeframe(5, TimeUnit::Week),
            timeframe(5, TimeUnit::Month),
            timeframe(2, TimeUnit::Day),
            timeframe(3, TimeUnit::Day),
        ] {
            let calendar = calendar(Grid::Utc, tf);
            let from = Grid::Utc.bucket_start_ms(tf, utc(2025, 11, 17, 0, 0));
            let mut at = from;
            for step in 1..80 {
                at = Grid::Utc.next_bucket_start_ms(tf, at);
                assert_eq!(calendar.after(from, f64::from(step)), at, "{tf:?} {step}");
                assert_eq!(calendar.steps(from, at), f64::from(step), "{tf:?} {step}");
                assert_eq!(calendar.after(at, f64::from(-step)), from, "{tf:?} -{step}");
            }
        }
    }

    #[test]
    fn a_stocks_bars_of_several_days_skip_the_buckets_that_are_all_weekend() {
        for count in [1, 2, 3, 4] {
            let tf = timeframe(count, TimeUnit::Day);
            let calendar = calendar(Grid::UsEquities, tf);
            let from = Grid::UsEquities.bucket_start_ms(tf, utc(2026, 11, 2, 0, 0));
            let mut at = from;
            for step in 1..40 {
                // The next bucket with a weekday in it.
                loop {
                    at = Grid::UsEquities.next_bucket_start_ms(tf, at);
                    let day = at.div_euclid(DAY_MS);
                    if (0..i64::from(count)).any(|i| session::is_weekday(day + i)) {
                        break;
                    }
                }
                assert_eq!(calendar.after(from, f64::from(step)), at, "{count}D {step}");
                assert_eq!(calendar.steps(from, at), f64::from(step), "{count}D {step}");
            }
        }
    }

    #[test]
    fn every_step_reads_back() {
        for (grid, timeframe) in [
            (Grid::Utc, Timeframe::HOUR_4),
            (Grid::UsEquities, Timeframe::MINUTE_5),
            (Grid::UsEquities, Timeframe::DAY_1),
            (Grid::UsEquities, Timeframe::WEEK_1),
            (Grid::Utc, Timeframe::MONTH_1),
        ] {
            let calendar = calendar(grid, timeframe);
            let from = grid.bucket_start_ms(timeframe, utc(2026, 11, 24, 15, 0));
            for steps in -400..400 {
                let at = calendar.after(from, f64::from(steps));
                let back = calendar.steps(from, at);
                assert!(
                    (back - f64::from(steps)).abs() < 1e-6,
                    "{grid:?} {timeframe:?} {steps}: {back}"
                );
            }
        }
    }
}
