//! Results releases: when each period's figures became public, and what they were.

use super::figure;
use crate::i18n::tr;
use crate::model::chart::events::new_york;
use crate::ui::fundamentals::{date, labels, link};
use crate::ui::kit::{self, column_chart, size};
use crate::ui::theme;
use degenview_fundamentals::{
    CompanyFacts, CompanyFilings, Day, MetricId, Observation, PeriodKind, ResultsRelease,
};
use eframe::egui::{self, Align, Align2, FontId, Layout, Sense, Ui, pos2, vec2};
use std::collections::HashMap;

const ROW_HEIGHT: f32 = 30.0;
const CHART_HEIGHT: f32 = 150.0;
const CHART_QUARTERS: usize = 12;
/// The columns' right edges, from the left of the row; the link sits past the last.
const COLUMNS: [f32; 5] = [110.0, 240.0, 340.0, 440.0, 560.0];

/// A metric's figure for the period ending on a day: the quarter's, else the year's.
fn by_end(facts: &CompanyFacts, metric: MetricId) -> HashMap<Day, Observation> {
    let mut by_end = HashMap::new();
    // A fiscal year's last quarter and the year end on one day: the quarter is the release's.
    for kind in [PeriodKind::Year, PeriodKind::HalfYear, PeriodKind::Quarter] {
        for observation in facts.series(metric, kind) {
            by_end.insert(observation.end, observation);
        }
    }
    by_end
}

pub(super) fn show(ui: &mut Ui, company: &CompanyFilings, facts: &CompanyFacts) {
    let releases = company.results();
    let eps = by_end(facts, MetricId::EpsDiluted);
    let revenue = by_end(facts, MetricId::Revenue);

    let quarters = facts.series(MetricId::EpsDiluted, PeriodKind::Quarter);
    let recent = &quarters[quarters.len().saturating_sub(CHART_QUARTERS)..];
    if !recent.is_empty() {
        ui.label(kit::text(
            labels::metric(MetricId::EpsDiluted),
            size::HEADLINE,
            kit::SEMIBOLD,
            theme::text_primary(),
        ));
        let columns: Vec<column_chart::Column> = recent
            .iter()
            .map(|quarter| column_chart::Column {
                label: labels::column(
                    PeriodKind::Quarter,
                    quarter.fiscal_year,
                    quarter.fiscal_part,
                ),
                value: Some(quarter.value()),
                text: figure(MetricId::EpsDiluted, quarter.value()),
            })
            .collect();
        column_chart::show(ui, &columns, CHART_HEIGHT, theme::UP);
        ui.add_space(10.0);
    }

    heading(ui);
    egui::ScrollArea::vertical()
        .id_salt("financials-earnings")
        .auto_shrink([false, false])
        .show_rows(ui, ROW_HEIGHT, releases.len(), |ui, range| {
            for release in &releases[range] {
                row(ui, company, release, &eps, &revenue);
            }
        });
}

fn heading(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
    let titles = [
        tr!("Reported"),
        tr!("Period ending"),
        tr!("Diluted EPS"),
        tr!("Total revenue"),
        tr!("Released as"),
    ];
    for (index, (title, right)) in titles.into_iter().zip(COLUMNS).enumerate() {
        let align = if index < 2 {
            Align2::LEFT_CENTER
        } else {
            Align2::RIGHT_CENTER
        };
        let x = if index == 0 {
            0.0
        } else if index == 1 {
            COLUMNS[0]
        } else {
            right
        };
        ui.painter().text(
            pos2(rect.left() + x, rect.center().y),
            align,
            title,
            FontId::proportional(size::SUBHEADLINE),
            theme::text_tertiary(),
        );
    }
    ui.painter()
        .hline(rect.x_range(), rect.bottom(), (1.0, theme::separator()));
}

fn row(
    ui: &mut Ui,
    company: &CompanyFilings,
    release: &ResultsRelease,
    eps: &HashMap<Day, Observation>,
    revenue: &HashMap<Day, Observation>,
) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::hover());
    ui.painter()
        .hline(rect.x_range(), rect.bottom(), (1.0, theme::separator()));
    let draw = |x: f32, align: Align2, words: String, colour| {
        ui.painter().text(
            pos2(rect.left() + x, rect.center().y),
            align,
            words,
            FontId::proportional(size::CALLOUT),
            colour,
        );
    };
    let period = release.period_end();
    let value = |series: &HashMap<Day, Observation>, metric: MetricId| {
        period
            .and_then(|end| series.get(&end))
            .map_or_else(|| "—".to_owned(), |o| figure(metric, o.value()))
    };
    draw(
        0.0,
        Align2::LEFT_CENTER,
        date(new_york(release.public_ms()).0),
        theme::text_primary(),
    );
    draw(
        COLUMNS[0],
        Align2::LEFT_CENTER,
        period.map_or_else(|| "—".to_owned(), date),
        theme::text_secondary(),
    );
    draw(
        COLUMNS[2],
        Align2::RIGHT_CENTER,
        value(eps, MetricId::EpsDiluted),
        theme::text_primary(),
    );
    draw(
        COLUMNS[3],
        Align2::RIGHT_CENTER,
        value(revenue, MetricId::Revenue),
        theme::text_primary(),
    );
    // A filing is never called an announcement.
    let released = if release.announcement.is_some() {
        tr!("Announcement")
    } else {
        tr!("Filing only")
    };
    draw(
        COLUMNS[4],
        Align2::RIGHT_CENTER,
        released.to_owned(),
        theme::text_secondary(),
    );
    if let Some(filing) = release.report.as_ref().or(release.announcement.as_ref()) {
        let area =
            egui::Rect::from_min_max(pos2(rect.left() + COLUMNS[4] + 20.0, rect.top()), rect.max);
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(area)
                .layout(Layout::left_to_right(Align::Center)),
        );
        link(&mut child, &filing.form, &filing.document_url(company.cik));
    }
}
