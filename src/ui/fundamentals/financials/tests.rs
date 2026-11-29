use super::*;
use crate::ui::render_tests::{Screen, gallery_dir};
use crate::ui::theme::{AppTheme, apply};
use degenview_fundamentals::{
    Cik, CorporateActions, Dataset, Dividend, Filing, Payment, Slot, testing,
};
use eframe::egui::{self, vec2};

fn slot<T>(value: T) -> Slot<T> {
    Slot {
        data: Some(Dataset {
            value: Arc::new(value),
            fetched_at_ms: 0,
        }),
        loading: false,
        error: None,
    }
}

fn day(text: &str) -> Day {
    text.parse().expect(text)
}

fn snapshot() -> Snapshot {
    let years: Vec<i32> = (2017..=2025).collect();
    let grow = |from: f64, by: f64| -> Vec<(i32, f64)> {
        years
            .iter()
            .enumerate()
            .map(|(i, &y)| (y, (from + by * i as f64) * 1e9))
            .collect()
    };
    let concepts = [
        ("Revenues", grow(229.0, 22.0)),
        ("CostOfRevenue", grow(141.0, 9.0)),
        ("OperatingExpenses", grow(26.0, 4.0)),
        ("ResearchAndDevelopmentExpense", grow(11.0, 2.5)),
        ("OperatingIncomeLoss", grow(61.0, 7.0)),
        ("NetIncomeLoss", grow(-12.0, 13.0)),
    ];
    let concepts: Vec<(&str, &[(i32, f64)])> = concepts
        .iter()
        .map(|(tag, values)| (*tag, values.as_slice()))
        .collect();
    let filing = |form: &str, filed: &str, accepted: &str, items: &[&str]| Filing {
        accession: format!("{form}-{filed}"),
        form: form.into(),
        filed: day(filed),
        period: day("2025-12-31").into(),
        accepted_ms: day(accepted).midnight_utc_ms() + 21 * 3_600_000,
        document: "doc.htm".into(),
        description: form.into(),
        items: items.iter().map(|item| (*item).to_owned()).collect(),
    };
    let mut release = filing("8-K", "2026-01-29", "2026-01-29", &["2.02"]);
    release.period = None;
    let dividends = ["2025-02-10", "2025-05-12", "2025-08-11", "2025-11-10"]
        .map(|ex| Dividend {
            id: ex.into(),
            ex_date: day(ex),
            record_date: None,
            payable_date: Some(day(ex).plus(3)),
            payment: Payment::Cash {
                amount: 0.26,
                currency: Some("USD".into()),
                special: false,
                character: Default::default(),
            },
        })
        .to_vec();
    Snapshot {
        actions: slot(CorporateActions {
            dividends,
            splits: Vec::new(),
        }),
        filings: slot(CompanyFilings {
            cik: Cik::new(320_193),
            name: "Apple Inc.".into(),
            industry: Some(("3571".into(), "Electronic Computers".into())),
            filings: vec![filing("10-K", "2026-01-30", "2026-01-30", &[]), release],
        }),
        facts: slot(testing::annual_facts(&concepts)),
    }
}

fn draw(screen: &mut Screen, state: &mut FinancialsState) -> egui::FullOutput {
    let snapshot = snapshot();
    let input = Input {
        symbol: "AAPL",
        snapshot: &snapshot,
        price: Some((232.5, "USD")),
        today: day("2026-02-02"),
    };
    let mut frame = |screen: &mut Screen| {
        screen.run(Vec::new(), |ui| {
            egui::Frame::new()
                .fill(theme::chrome())
                .inner_margin(egui::Margin::same(20))
                .show(ui, |ui| show(ui, state, &input));
        })
    };
    for _ in 0..3 {
        frame(screen);
    }
    frame(screen)
}

fn words(page: Page) -> (Vec<String>, egui::FullOutput) {
    let mut screen = Screen::new(vec2(920.0, 700.0));
    let mut state = FinancialsState {
        page,
        ..FinancialsState::default()
    };
    let output = draw(&mut screen, &mut state);
    (Screen::words(&output), output)
}

fn assert_says(page: Page, expected: &[&str]) {
    let (words, _) = words(page);
    for word in expected {
        assert!(words.iter().any(|found| found == word), "{page:?}: {word}");
    }
}

#[test]
fn a_statement_shows_the_company_its_metrics_and_only_reported_periods() {
    let (found, output) = words(Page::Statements);
    let has = |text: &str| found.iter().any(|word| word == text);
    // The year is written twice: under the chart, then over the table.
    let on_screen: Vec<bool> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.text() == "2025" => Some(
                clipped
                    .clip_rect
                    .contains(text.pos + text.galley.size() / 2.0),
            ),
            _ => None,
        })
        .collect();
    assert_eq!(
        on_screen,
        [true, true],
        "the newest year's column is on screen"
    );
    for word in [
        "Apple Inc.",
        "AAPL · Electronic Computers",
        "Total revenue",
        "Gross profit",
        "Net income",
        "Figures in USD",
        "Annual",
    ] {
        assert!(has(word), "{word}");
    }
    assert!(!has("Quarterly"), "only annual figures were reported");
    assert!(!has("Income taxes"), "no figures, no row");
}

#[test]
fn the_overview_values_what_it_can_and_says_why_not_for_the_rest() {
    assert_says(
        Page::Overview,
        &[
            "Valuation",
            "Market capitalization",
            // No share count was reported.
            "Share count unknown",
            "Dividend yield",
            "0.45%",
            "Announced",
            "Jan 29, 2026",
        ],
    );
}

#[test]
fn earnings_and_dividends_list_what_happened() {
    assert_says(
        Page::Earnings,
        &["Jan 29, 2026", "Announcement", "Reported", "10-K"],
    );
    assert_says(
        Page::Dividends,
        &["1.04", "Quarterly", "Cash dividend", "Nov 10, 2025"],
    );
    assert_says(Page::Statistics, &["Gross margin", "Net margin"]);
}

/// Pictures to look at; written when `DEGENVIEW_GALLERY_DIR` is set.
#[test]
fn the_pages_draw_in_both_themes() {
    let _theme = crate::ui::theme::RestoreDefaultTheme;
    for (name, app_theme) in [("dark", AppTheme::Dark), ("light", AppTheme::Light)] {
        for page in Page::ALL {
            let mut screen = Screen::new(vec2(920.0, 700.0));
            apply(&screen.ctx, app_theme);
            let mut state = FinancialsState {
                page,
                ..FinancialsState::default()
            };
            let output = draw(&mut screen, &mut state);
            if gallery_dir().is_some() {
                screen.save(&format!("financials-{page:?}-{name}"), output);
            }
        }
    }
}
