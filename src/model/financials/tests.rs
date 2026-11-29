use super::*;
use degenview_fundamentals::{Industry, Statement, testing};

/// Two fiscal years of annual net income and revenue.
fn facts() -> CompanyFacts {
    testing::annual_facts(&[
        ("Revenues", &[(2022, 200.0), (2023, 250.0), (2024, 200.0)]),
        ("NetIncomeLoss", &[(2023, -10.0), (2024, 5.0)]),
    ])
}

#[test]
fn rows_without_figures_are_left_out_and_growth_compares_with_a_year_before() {
    let table = build(
        &facts(),
        Statement::Income.rows(Industry::General),
        PeriodKind::Year,
    );
    assert_eq!(
        table
            .columns
            .iter()
            .map(|c| c.fiscal_year)
            .collect::<Vec<_>>(),
        [2022, 2023, 2024]
    );
    assert_eq!(
        table.rows.iter().map(|r| r.metric).collect::<Vec<_>>(),
        [MetricId::Revenue, MetricId::NetIncome]
    );
    let growth = |row: usize| -> Vec<Option<f64>> {
        table.rows[row]
            .cells
            .iter()
            .map(|cell| cell.as_ref().and_then(|cell| cell.growth))
            .collect()
    };
    assert_eq!(growth(0), [None, Some(0.25), Some(-0.2)]);
    // From a loss of 10 to a profit of 5 is up by one and a half times the loss's size.
    assert_eq!(growth(1), [None, None, Some(1.5)]);
    assert!(table.rows[1].cells[0].is_none(), "not reported, not zero");
}

#[test]
fn only_periods_that_were_reported_are_offered() {
    let facts = facts();
    let rows = Statement::Income.rows(Industry::General);
    assert!(build(&facts, rows, PeriodKind::Quarter).is_empty());
    assert!(!build(&facts, rows, PeriodKind::Year).is_empty());
}
