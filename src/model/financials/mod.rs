//! The financials views' tables: a statement's metrics against the periods they were reported
//! for, with the change from a year before. Pure.

pub mod dividends;
#[cfg(test)]
mod tests;

use degenview_fundamentals::{CompanyFacts, MetricId, Observation, PeriodKind, StatementRow};
use std::collections::BTreeMap;

/// The newest periods a table shows: five years of quarters, or more of longer periods.
pub const MAX_COLUMNS: usize = 20;

/// One period.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Column {
    pub fiscal_year: i32,
    pub fiscal_part: Option<u8>,
}

#[derive(Clone, Debug)]
pub struct Cell {
    pub observation: Observation,
    /// The change from the same period a year before, as a fraction of that figure's size.
    pub growth: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct Row {
    pub metric: MetricId,
    /// A part of the row above that is not one itself.
    pub part: bool,
    /// One per column of the table.
    pub cells: Vec<Option<Cell>>,
}

#[derive(Clone, Debug, Default)]
pub struct Table {
    /// Oldest first.
    pub columns: Vec<Column>,
    /// Rows with a figure in some column.
    pub rows: Vec<Row>,
}

impl Table {
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

/// A metric's observations by period.
type Values = BTreeMap<(i32, u8), Observation>;

/// A period's place in time, whatever the day it ends on.
fn key(observation: &Observation) -> (i32, u8) {
    (
        observation.fiscal_year,
        observation.fiscal_part.unwrap_or(0),
    )
}

/// The change from `before` to `now`; none from nothing or zero.
fn growth(now: f64, before: Option<f64>) -> Option<f64> {
    before
        .filter(|before| *before != 0.0)
        .map(|before| (now - before) / before.abs())
}

pub fn build(facts: &CompanyFacts, rows: &[StatementRow], kind: PeriodKind) -> Table {
    let series: Vec<(StatementRow, Values)> = rows
        .iter()
        .map(|&row| {
            let values = facts
                .series(row.metric, kind)
                .into_iter()
                .map(|observation| (key(&observation), observation))
                .collect();
            (row, values)
        })
        .collect();
    let mut periods: Vec<(i32, u8)> = series
        .iter()
        .flat_map(|(_, values)| values.keys().copied())
        .collect();
    periods.sort_unstable();
    periods.dedup();
    let periods = periods.split_off(periods.len().saturating_sub(MAX_COLUMNS));
    let rows = series
        .iter()
        .filter_map(|(row, values)| {
            let cells: Vec<Option<Cell>> = periods
                .iter()
                .map(|&(year, part)| {
                    let observation = values.get(&(year, part))?;
                    let before = values.get(&(year - 1, part)).map(Observation::value);
                    Some(Cell {
                        growth: growth(observation.value(), before),
                        observation: observation.clone(),
                    })
                })
                .collect();
            cells.iter().any(Option::is_some).then_some(Row {
                metric: row.metric,
                part: row.part,
                cells,
            })
        })
        .collect();
    Table {
        columns: periods
            .into_iter()
            .map(|(fiscal_year, part)| Column {
                fiscal_year,
                fiscal_part: (part > 0).then_some(part),
            })
            .collect(),
        rows,
    }
}
