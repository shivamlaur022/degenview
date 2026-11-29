//! The overview: what the market makes of the company at the latest price, how it earns and
//! stands, and its latest results.

use super::{Input, figure};
use crate::i18n::tr;
use crate::model::chart::events::{new_york, text};
use crate::model::financials::dividends;
use crate::model::watchlist::quote::compact_number;
use crate::ui::fundamentals::{date, labels};
use crate::ui::kit::{self, size};
use crate::ui::theme;
use degenview_fundamentals::{
    CompanyFacts, CompanyFilings, Industry, MetricId, Payment, PeriodKind, Unavailable,
    ValuationId, ValuationInput, valuation,
};
use eframe::egui::{self, Align, Layout, Ui, vec2};

const ROW_HEIGHT: f32 = 24.0;
const COLUMN_GAP: f32 = 36.0;

fn valued(id: ValuationId, value: f64) -> String {
    match id {
        ValuationId::MarketCap | ValuationId::EnterpriseValue => {
            let sign = if value < 0.0 { "−" } else { "" };
            format!("{sign}{}", compact_number(value.abs()))
        }
        ValuationId::PriceToEarnings
        | ValuationId::PriceToSales
        | ValuationId::PriceToBook
        | ValuationId::EvToEbitda => format!("{value:.2}"),
        ValuationId::EarningsYield
        | ValuationId::DividendYield
        | ValuationId::FreeCashFlowYield => format!("{value:.2}%").replace('-', "−"),
    }
}

/// A name and its value; a value that cannot be given says why, dimmed.
fn row(ui: &mut Ui, name: &str, value: Result<String, &str>) {
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), ROW_HEIGHT),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.label(kit::text(
                name,
                size::CALLOUT,
                kit::REGULAR,
                theme::text_secondary(),
            ));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (words, colour) = match value {
                    Ok(words) => (words, theme::text_primary()),
                    Err(reason) => (reason.to_owned(), theme::text_tertiary()),
                };
                ui.label(kit::text(words, size::CALLOUT, kit::MEDIUM, colour));
            });
        },
    );
}

fn heading(ui: &mut Ui, words: &str) {
    ui.add_space(8.0);
    ui.label(kit::text(
        words,
        size::HEADLINE,
        kit::SEMIBOLD,
        theme::text_primary(),
    ));
    ui.add_space(2.0);
    kit::divider(ui);
}

/// The latest value of a metric over twelve months, else its latest year, else its latest
/// quarter's balance.
fn latest(facts: &CompanyFacts, metric: MetricId) -> Option<f64> {
    [
        PeriodKind::TrailingTwelveMonths,
        PeriodKind::Year,
        PeriodKind::Quarter,
    ]
    .into_iter()
    .filter_map(|kind| facts.series(metric, kind).pop())
    .max_by_key(|observation| observation.end)
    .map(|observation| observation.value())
}

fn metric_rows(ui: &mut Ui, facts: &CompanyFacts, metrics: &[MetricId]) {
    for &metric in metrics {
        let value = latest(facts, metric)
            .map(|value| figure(metric, value))
            .ok_or_else(|| labels::unavailable(Unavailable::NotReported));
        row(ui, labels::metric(metric), value);
    }
}

pub(super) fn show(
    ui: &mut Ui,
    input: &Input,
    company: &CompanyFilings,
    facts: &CompanyFacts,
    industry: Industry,
) {
    use MetricId as M;
    let actions = input.snapshot.actions.data.as_ref().map(|d| &*d.value);
    let values = valuation(&ValuationInput {
        facts,
        filings: company,
        actions,
        price: input.price,
        today: input.today,
    });
    egui::ScrollArea::vertical()
        .id_salt("financials-overview")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let width = (ui.available_width() - COLUMN_GAP) / 2.0;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = COLUMN_GAP;
                ui.vertical(|ui| {
                    ui.set_width(width);
                    heading(ui, tr!("Valuation"));
                    for (id, value) in &values {
                        let value = value
                            .map(|value| valued(*id, value))
                            .map_err(labels::unavailable);
                        row(ui, labels::valuation(*id), value);
                    }
                    heading(ui, tr!("Per share"));
                    metric_rows(ui, facts, &[M::EpsDiluted, M::BookValuePerShare]);
                    if let Some((price, currency)) = input.price {
                        let price = format!("{} {currency}", text::amount(price));
                        row(ui, tr!("Last price"), Ok(price));
                    }
                });
                ui.vertical(|ui| {
                    ui.set_width(width);
                    heading(ui, tr!("Income"));
                    let general = [M::Revenue, M::NetIncome, M::GrossMargin, M::NetMargin];
                    let finance = [M::Revenue, M::NetIncome, M::NetMargin];
                    metric_rows(
                        ui,
                        facts,
                        if industry == Industry::General {
                            &general
                        } else {
                            &finance
                        },
                    );
                    heading(ui, tr!("Returns and debt"));
                    metric_rows(
                        ui,
                        facts,
                        &[M::ReturnOnEquity, M::ReturnOnAssets, M::DebtToEquity],
                    );
                    heading(ui, tr!("Latest results"));
                    match company.results().first() {
                        Some(release) => {
                            let day = date(new_york(release.public_ms()).0);
                            let name = if release.announcement.is_some() {
                                tr!("Announced")
                            } else {
                                tr!("Results filed")
                            };
                            row(ui, name, Ok(day));
                            let period = release
                                .period_end()
                                .map(date)
                                .ok_or_else(|| tr!("Not yet reported"));
                            row(ui, tr!("Period ending"), period);
                        }
                        None => row(
                            ui,
                            tr!("Announced"),
                            Err(labels::unavailable(Unavailable::NotReported)),
                        ),
                    }
                    // Only what has been announced; a pattern of past dates is not a date.
                    if let Some(next) =
                        actions.and_then(|actions| dividends::summary(actions, input.today).next)
                    {
                        heading(ui, tr!("Next dividend"));
                        row(ui, tr!("Ex-dividend date"), Ok(date(next.ex_date)));
                        if let Payment::Cash { amount, .. } = next.payment {
                            row(ui, tr!("Amount"), Ok(text::amount(amount)));
                        }
                    }
                });
            });
        });
}
