//! A security's regular cash dividends summed up: a year's total, how often they come, how they
//! grew. Amounts are restated for splits made since, so years compare. Special dividends, returns
//! of capital and stock dividends are listed but not counted.

use degenview_fundamentals::{
    CashCharacter, CorporateActions, Day, Dividend, Payment, split_factor,
};

/// How often regular dividends came in the last year.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Frequency {
    Monthly,
    Quarterly,
    SemiAnnual,
    Annual,
}

#[derive(Clone, Debug, Default)]
pub struct Summary {
    /// Regular cash dividends with an ex-date in the last 365 days.
    pub last_year: f64,
    pub frequency: Option<Frequency>,
    /// Totals by calendar year of the ex-date, oldest first; the current year is not over.
    pub by_year: Vec<(i32, f64)>,
    /// The last complete year's total against the one before, as a fraction.
    pub growth: Option<f64>,
    /// The next dividend announced.
    pub next: Option<Dividend>,
}

/// A regular cash amount per share, restated for splits since.
fn regular(dividend: &Dividend, actions: &CorporateActions, today: Day) -> Option<f64> {
    match &dividend.payment {
        Payment::Cash {
            amount,
            special: false,
            character: CashCharacter::Dividend,
            ..
        } => Some(amount / split_factor(&actions.splits, dividend.ex_date, today)),
        _ => None,
    }
}

pub fn summary(actions: &CorporateActions, today: Day) -> Summary {
    let paid: Vec<(Day, f64)> = actions
        .dividends
        .iter()
        .filter(|dividend| dividend.ex_date <= today)
        .filter_map(|dividend| Some((dividend.ex_date, regular(dividend, actions, today)?)))
        .collect();
    let since = today.plus(-365);
    let recent: Vec<f64> = paid
        .iter()
        .filter(|(day, _)| *day > since)
        .map(|(_, amount)| *amount)
        .collect();
    let frequency = match recent.len() {
        0 => None,
        1 => Some(Frequency::Annual),
        2 => Some(Frequency::SemiAnnual),
        3..=5 => Some(Frequency::Quarterly),
        _ => Some(Frequency::Monthly),
    };
    let mut by_year: Vec<(i32, f64)> = Vec::new();
    for (day, amount) in &paid {
        let year = day.ymd().0;
        match by_year.last_mut() {
            Some((last, total)) if *last == year => *total += amount,
            _ => by_year.push((year, *amount)),
        }
    }
    let this_year = today.ymd().0;
    let total = |year: i32| by_year.iter().find(|(y, _)| *y == year).map(|(_, t)| *t);
    let growth = total(this_year - 1)
        .zip(total(this_year - 2))
        .filter(|(_, before)| *before > 0.0)
        .map(|(last, before)| (last - before) / before);
    Summary {
        last_year: recent.iter().sum(),
        frequency,
        growth,
        next: actions
            .dividends
            .iter()
            .find(|dividend| dividend.ex_date > today)
            .cloned(),
        by_year,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use degenview_fundamentals::Split;

    fn day(text: &str) -> Day {
        text.parse().expect(text)
    }

    fn dividend(ex_date: &str, amount: f64, special: bool) -> Dividend {
        Dividend {
            id: ex_date.into(),
            ex_date: day(ex_date),
            record_date: None,
            payable_date: None,
            payment: Payment::Cash {
                amount,
                currency: Some("USD".into()),
                special,
                character: CashCharacter::Dividend,
            },
        }
    }

    #[test]
    fn years_compare_across_a_split_and_leave_out_specials_and_the_future() {
        let actions = CorporateActions {
            dividends: vec![
                dividend("2023-03-01", 4.0, false),
                dividend("2023-09-01", 4.0, false),
                dividend("2024-03-01", 1.1, false),
                dividend("2024-05-01", 5.0, true),
                dividend("2024-09-01", 1.1, false),
                dividend("2025-03-01", 1.2, false),
                dividend("2025-09-01", 1.2, false),
            ],
            splits: vec![Split {
                id: "s".into(),
                ex_date: day("2024-01-02"),
                record_date: None,
                payable_date: None,
                old_shares: 1.0,
                new_shares: 4.0,
            }],
        };
        let summary = summary(&actions, day("2025-06-01"));
        assert_eq!(summary.by_year, [(2023, 2.0), (2024, 2.2), (2025, 1.2)]);
        assert!((summary.growth.expect("growth") - 0.1).abs() < 1e-9);
        assert_eq!(summary.frequency, Some(Frequency::SemiAnnual));
        assert!((summary.last_year - 2.3).abs() < 1e-9);
        assert_eq!(summary.next.expect("announced").ex_date, day("2025-09-01"));
    }
}
