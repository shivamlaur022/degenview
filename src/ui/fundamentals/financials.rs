//! A company's financials: its three statements by period, and its filings.

use crate::i18n::{datetime, tr};
use crate::model::chart::events::text;
use crate::model::financials::{self, Cell, Table};
use crate::model::watchlist::quote::compact_number;
use crate::ui::fundamentals::{labels, message};
use crate::ui::icons::{self, Icon};
use crate::ui::kit::{self, TabItem, column_chart, size};
use crate::ui::theme;
use degenview_fundamentals::{
    CompanyFacts, CompanyFilings, Day, Filing, Industry, MetricId, MetricUnit, PeriodKind,
    Snapshot, Statement,
};
use eframe::egui::{self, Align, Align2, FontId, Id, Layout, Rect, Sense, Ui, pos2, vec2};
use std::sync::Arc;

const LABEL_WIDTH: f32 = 232.0;
const COLUMN_WIDTH: f32 = 96.0;
const ROW_HEIGHT: f32 = 38.0;
const HEADER_HEIGHT: f32 = 26.0;
const CHART_HEIGHT: f32 = 168.0;
const KINDS: [PeriodKind; 4] = [
    PeriodKind::Quarter,
    PeriodKind::HalfYear,
    PeriodKind::Year,
    PeriodKind::TrailingTwelveMonths,
];

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Page {
    #[default]
    Income,
    BalanceSheet,
    CashFlow,
    Filings,
}

impl Page {
    const ALL: [Self; 4] = [
        Self::Income,
        Self::BalanceSheet,
        Self::CashFlow,
        Self::Filings,
    ];

    fn statement(self) -> Option<Statement> {
        match self {
            Self::Income => Some(Statement::Income),
            Self::BalanceSheet => Some(Statement::BalanceSheet),
            Self::CashFlow => Some(Statement::CashFlow),
            Self::Filings => None,
        }
    }

    fn title(self) -> &'static str {
        self.statement()
            .map_or_else(|| tr!("Filings"), labels::statement)
    }

    fn icon(self) -> Icon {
        match self {
            Self::Income => Icon::BarChart,
            Self::BalanceSheet => Icon::SplitColumns,
            Self::CashFlow => Icon::ArrowLeftRight,
            Self::Filings => Icon::DocText,
        }
    }
}

/// What the tables were built from.
#[derive(PartialEq)]
struct Built {
    facts: usize,
    page: Page,
    industry: Industry,
}

/// What the view remembers between frames.
#[derive(Default)]
pub struct FinancialsState {
    pub page: Page,
    kind: Option<PeriodKind>,
    /// The row the chart draws.
    chosen: Option<MetricId>,
    /// Rows whose parts are folded away.
    folded: Vec<MetricId>,
    built: Option<(Built, Vec<(PeriodKind, Table)>)>,
    /// The table starts at its newest periods once.
    scroll_to_newest: bool,
}

impl FinancialsState {
    /// Forgets what belongs to the company that was shown.
    pub fn reset(&mut self) {
        self.chosen = None;
        self.folded.clear();
        self.built = None;
        self.scroll_to_newest = true;
    }

    /// The tables of the page, one per kind of period that has figures. Built when the facts or
    /// the page change, not each frame.
    fn tables(&mut self, facts: &Arc<CompanyFacts>, industry: Industry) -> &[(PeriodKind, Table)] {
        let key = Built {
            facts: Arc::as_ptr(facts) as usize,
            page: self.page,
            industry,
        };
        if self.built.as_ref().is_none_or(|(built, _)| *built != key) {
            let rows = self
                .page
                .statement()
                .map_or(&[][..], |statement| statement.rows(industry));
            let tables = KINDS
                .into_iter()
                .map(|kind| (kind, financials::build(facts, rows, kind)))
                .filter(|(_, table)| !table.is_empty())
                .collect();
            self.built = Some((key, tables));
            self.scroll_to_newest = true;
        }
        self.built.as_ref().map_or(&[], |(_, tables)| tables)
    }
}

/// The view of `snapshot` for the security `symbol`.
pub fn show(ui: &mut Ui, state: &mut FinancialsState, symbol: &str, snapshot: &Snapshot) {
    let company = snapshot.filings.data.as_ref().map(|d| d.value.clone());
    header(ui, symbol, company.as_deref(), snapshot);
    ui.add_space(10.0);
    let items: Vec<TabItem<Page>> = Page::ALL
        .into_iter()
        .map(|page| TabItem {
            value: page,
            title: page.title(),
            icon: page.icon(),
            count: 0,
        })
        .collect();
    let before = state.page;
    kit::tab_bar(ui, Id::new("financials-pages"), &items, &mut state.page);
    if before != state.page {
        state.chosen = None;
    }
    ui.add_space(12.0);

    if state.page == Page::Filings {
        match &company {
            Some(company) => filings(ui, company),
            None => waiting(
                ui,
                snapshot.filings.loading,
                snapshot.filings.error.as_ref(),
            ),
        }
        return;
    }
    let Some(facts) = snapshot.facts.data.as_ref().map(|d| d.value.clone()) else {
        waiting(ui, snapshot.facts.loading, snapshot.facts.error.as_ref());
        return;
    };
    let industry = company
        .as_deref()
        .and_then(|company| company.industry.as_ref())
        .map_or_else(Industry::default, |(code, _)| Industry::from_sic(code));
    let wanted = state.kind;
    let tables = state.tables(&facts, industry);
    let offered: Vec<PeriodKind> = tables.iter().map(|(kind, _)| *kind).collect();
    let Some(first) = offered.first().copied() else {
        kit::empty_state(
            ui,
            ui.available_rect_before_wrap(),
            Icon::DocText,
            tr!("No figures to show"),
            tr!("The company's filings hold none of this statement's figures."),
        );
        return;
    };
    let mut kind = wanted
        .filter(|kind| offered.contains(kind))
        .unwrap_or(first);
    let options: Vec<(PeriodKind, &str)> = offered
        .iter()
        .map(|&kind| (kind, labels::period(kind)))
        .collect();
    ui.horizontal(|ui| {
        kit::segmented(ui, Id::new("financials-period"), &options, &mut kind);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if let Some(currency) = &facts.currency {
                caption(ui, &tr!("Figures in {currency}", currency = currency));
            }
        });
    });
    if wanted != Some(kind) {
        state.kind = Some(kind);
        state.scroll_to_newest = true;
    }
    let FinancialsState {
        built,
        chosen,
        folded,
        scroll_to_newest,
        ..
    } = state;
    let Some(table) = built
        .as_ref()
        .and_then(|(_, tables)| tables.iter().find(|(k, _)| *k == kind))
        .map(|(_, table)| table)
    else {
        return;
    };
    ui.add_space(8.0);
    chart(ui, table, kind, *chosen);
    ui.add_space(8.0);
    grid(ui, table, kind, chosen, folded, scroll_to_newest);
}

fn caption(ui: &mut Ui, words: &str) {
    ui.label(kit::text(
        words,
        size::SUBHEADLINE,
        kit::REGULAR,
        theme::text_secondary(),
    ));
}

fn header(ui: &mut Ui, symbol: &str, company: Option<&CompanyFilings>, snapshot: &Snapshot) {
    let name = company.map_or(symbol, |company| company.name.as_str());
    ui.label(kit::text(name, 20.0, kit::SEMIBOLD, theme::text_primary()));
    let industry = company
        .and_then(|c| c.industry.as_ref())
        .map(|(_, name)| name);
    let line = match industry {
        Some(industry) => tr!(
            "{symbol} · {industry}",
            symbol = symbol,
            industry = industry
        ),
        None => symbol.to_owned(),
    };
    caption(ui, &line);
    // A failed refresh leaves the older figures on show, and says so.
    let stale = snapshot.facts.data.is_some() && snapshot.facts.error.is_some();
    if let (true, Some(error)) = (stale, &snapshot.facts.error) {
        caption(ui, &message::error(error));
    }
}

fn waiting(ui: &mut Ui, loading: bool, error: Option<&degenview_fundamentals::Error>) {
    match error {
        Some(error) if !loading => kit::empty_state(
            ui,
            ui.available_rect_before_wrap(),
            Icon::DocText,
            tr!("Financials unavailable"),
            &message::error(error),
        ),
        _ => kit::loading::message(ui, ui.available_rect_before_wrap(), tr!("Loading filings…")),
    }
}

/// A figure as it is written in a table.
fn figure(metric: MetricId, value: f64) -> String {
    match metric.unit() {
        MetricUnit::MoneyPerShare => {
            let amount = text::amount(value.abs());
            if value < 0.0 {
                format!("−{amount}")
            } else {
                amount
            }
        }
        MetricUnit::Money | MetricUnit::Shares => compact_number(value).replace('-', "−"),
    }
}

fn percent(fraction: f64) -> String {
    format!("{:+.1}%", fraction * 100.0).replace('-', "−")
}

fn chart(ui: &mut Ui, table: &Table, kind: PeriodKind, chosen: Option<MetricId>) {
    let Some(row) = table
        .rows
        .iter()
        .find(|row| Some(row.metric) == chosen)
        .or_else(|| table.rows.first())
    else {
        return;
    };
    ui.label(kit::text(
        labels::metric(row.metric),
        size::HEADLINE,
        kit::SEMIBOLD,
        theme::text_primary(),
    ));
    let columns: Vec<column_chart::Column> = table
        .columns
        .iter()
        .zip(&row.cells)
        .map(|(column, cell)| column_chart::Column {
            label: labels::column(kind, column.fiscal_year, column.fiscal_part),
            value: cell.as_ref().map(|c| c.observation.value()),
            text: cell
                .as_ref()
                .map_or_else(String::new, |c| figure(row.metric, c.observation.value())),
        })
        .collect();
    column_chart::show(ui, &columns, CHART_HEIGHT, theme::UP);
}

/// The statement: metric names stay at the left and period names at the top while the figures
/// scroll under them.
fn grid(
    ui: &mut Ui,
    table: &Table,
    kind: PeriodKind,
    chosen: &mut Option<MetricId>,
    folded: &mut Vec<MetricId>,
    scroll_to_newest: &mut bool,
) {
    // Parts follow the row they belong to, and go when it is folded.
    let mut parent = None;
    let mut shown = Vec::new();
    for (at, row) in table.rows.iter().enumerate() {
        if !row.part {
            parent = Some(row.metric);
        }
        if row.part && parent.is_some_and(|parent| folded.contains(&parent)) {
            continue;
        }
        let has_parts = !row.part && table.rows.get(at + 1).is_some_and(|next| next.part);
        shown.push((row, has_parts));
    }
    let content = vec2(
        LABEL_WIDTH + table.columns.len() as f32 * COLUMN_WIDTH,
        HEADER_HEIGHT + shown.len() as f32 * ROW_HEIGHT,
    );
    // Measured here: on its first, sizing frame the area's own viewport is boundless.
    let newest = (content.x - ui.available_width()).max(0.0);
    let mut area = egui::ScrollArea::both()
        .id_salt("financials-grid")
        .auto_shrink([false, false]);
    if *scroll_to_newest {
        area = area.horizontal_scroll_offset(newest);
    }
    area.show_viewport(ui, |ui, viewport| {
        let (rect, _) = ui.allocate_exact_size(
            vec2(content.x.max(viewport.width()), content.y),
            Sense::hover(),
        );
        let origin = rect.min;
        // Kept being asked until the area is there: its first frame only measures.
        if viewport.min.x >= newest - 1.0 && viewport.width() < content.x + newest {
            *scroll_to_newest = false;
        } else if *scroll_to_newest {
            ui.ctx().request_repaint();
        }
        // The edges of what is visible, in the content's own coordinates.
        let left = origin.x + viewport.min.x;
        let top = origin.y + viewport.min.y;
        let painter = ui.painter().clone();
        let body = Rect::from_min_max(
            pos2(left + LABEL_WIDTH, top + HEADER_HEIGHT),
            pos2(left + viewport.width(), top + viewport.height()),
        );
        for (line, (row, has_parts)) in shown.iter().enumerate() {
            let y = origin.y + HEADER_HEIGHT + line as f32 * ROW_HEIGHT;
            let across = Rect::from_x_y_ranges(left..=left + viewport.width(), y..=y + ROW_HEIGHT);
            if across.bottom() < top + HEADER_HEIGHT || across.top() > top + viewport.height() {
                continue;
            }
            let seen = across.intersect(Rect::from_min_max(
                pos2(left, top + HEADER_HEIGHT),
                pos2(f32::INFINITY, f32::INFINITY),
            ));
            if chosen.is_some_and(|metric| metric == row.metric) {
                painter.rect_filled(seen, 0.0, theme::selected_tint(false));
            }
            painter.hline(across.x_range(), across.bottom(), (1.0, theme::separator()));
            for (index, cell) in row.cells.iter().enumerate() {
                let x = origin.x + LABEL_WIDTH + index as f32 * COLUMN_WIDTH;
                let slot = Rect::from_min_size(pos2(x, y), vec2(COLUMN_WIDTH, ROW_HEIGHT));
                if !slot.intersects(body) {
                    continue;
                }
                value(
                    ui,
                    slot.intersect(body),
                    slot,
                    row.metric,
                    cell.as_ref(),
                    (row.metric, index),
                );
            }
            // The name, over whatever scrolled under it.
            let name = Rect::from_min_max(
                pos2(left, seen.top()),
                pos2(left + LABEL_WIDTH, seen.bottom()),
            );
            painter.rect_filled(
                name.shrink2(vec2(0.0, 0.5)),
                0.0,
                if chosen.is_some_and(|metric| metric == row.metric) {
                    theme::chrome().blend(theme::selected_tint(false))
                } else {
                    theme::chrome()
                },
            );
            let response = ui.interact(
                name,
                Id::new(("financials-row", row.metric)),
                Sense::click(),
            );
            let response = crate::ui::accessibility::label(response, labels::metric(row.metric));
            if response.clicked() {
                *chosen = Some(row.metric);
                if *has_parts {
                    match folded.iter().position(|metric| *metric == row.metric) {
                        Some(at) => {
                            folded.remove(at);
                        }
                        None => folded.push(row.metric),
                    }
                }
            }
            let clipped = painter.with_clip_rect(name);
            let indent = if row.part { 30.0 } else { 18.0 };
            if *has_parts {
                let chevron = Rect::from_center_size(
                    pos2(left + 8.0, y + ROW_HEIGHT / 2.0),
                    egui::Vec2::splat(10.0),
                );
                let icon = if folded.contains(&row.metric) {
                    Icon::ChevronRight
                } else {
                    Icon::ChevronDown
                };
                icons::paint(&clipped, chevron, icon, theme::text_tertiary());
            }
            let weight = if row.part { kit::REGULAR } else { kit::MEDIUM };
            let words = kit::galley(
                ui,
                labels::metric(row.metric),
                size::CALLOUT,
                weight,
                if row.part {
                    theme::text_secondary()
                } else {
                    theme::text_primary()
                },
                LABEL_WIDTH - indent - 8.0,
            );
            clipped.galley(
                pos2(left + indent, y + (ROW_HEIGHT - words.size().y) / 2.0),
                words,
                theme::text_primary(),
            );
        }
        // The period names, over whatever scrolled under them.
        let band = Rect::from_min_size(pos2(left, top), vec2(viewport.width(), HEADER_HEIGHT));
        painter.rect_filled(band, 0.0, theme::chrome());
        painter.hline(band.x_range(), band.bottom(), (1.0, theme::separator()));
        let headings =
            painter.with_clip_rect(Rect::from_min_max(pos2(left + LABEL_WIDTH, top), band.max));
        for (index, column) in table.columns.iter().enumerate() {
            let right = origin.x + LABEL_WIDTH + (index + 1) as f32 * COLUMN_WIDTH;
            headings.text(
                pos2(right - 10.0, top + HEADER_HEIGHT / 2.0),
                Align2::RIGHT_CENTER,
                labels::column(kind, column.fiscal_year, column.fiscal_part),
                FontId::proportional(size::SUBHEADLINE),
                theme::text_secondary(),
            );
        }
    });
}

/// One figure, with its change from a year before under it. Hovering says where it came from.
fn value(
    ui: &mut Ui,
    visible: Rect,
    slot: Rect,
    metric: MetricId,
    cell: Option<&Cell>,
    id: (MetricId, usize),
) {
    let painter = ui.painter().with_clip_rect(visible);
    let right = slot.right() - 10.0;
    let Some(cell) = cell else {
        painter.text(
            pos2(right, slot.center().y),
            Align2::RIGHT_CENTER,
            "—",
            FontId::proportional(size::CALLOUT),
            theme::text_tertiary(),
        );
        return;
    };
    let observation = &cell.observation;
    let number = observation.value();
    let colour = if number < 0.0 {
        theme::DOWN
    } else {
        theme::text_primary()
    };
    let up = if cell.growth.is_some() { 7.0 } else { 0.0 };
    painter.text(
        pos2(right, slot.center().y - up),
        Align2::RIGHT_CENTER,
        figure(metric, number),
        FontId::proportional(size::CALLOUT),
        colour,
    );
    if let Some(growth) = cell.growth {
        painter.text(
            pos2(right, slot.center().y + 8.0),
            Align2::RIGHT_CENTER,
            percent(growth),
            FontId::proportional(size::CAPTION),
            if growth < 0.0 { theme::DOWN } else { theme::UP },
        );
    }
    ui.interact(visible, Id::new(("financials-cell", id)), Sense::hover())
        .on_hover_ui(|ui| provenance(ui, metric, cell));
}

fn date(day: Day) -> String {
    let (year, month, day) = day.ymd();
    datetime::date(i64::from(year), i64::from(month), i64::from(day))
}

/// Where a figure came from.
fn provenance(ui: &mut Ui, metric: MetricId, cell: &Cell) {
    let observation = &cell.observation;
    ui.set_max_width(320.0);
    ui.label(tr!(
        "Period {start} to {end}",
        start = date(observation.start),
        end = date(observation.end)
    ));
    ui.label(tr!(
        "{form} filed {date}",
        form = observation.latest.form,
        date = date(observation.latest.filed)
    ));
    ui.label(tr!(
        "Accession {number}",
        number = observation.latest.accession
    ));
    match &observation.concept {
        Some(concept) => ui.label(concept),
        None => ui.label(tr!("Worked out from other figures")),
    };
    if observation.derived && observation.concept.is_some() {
        ui.label(tr!("Derived from year-to-date figures"));
    }
    if observation.approximate {
        ui.label(tr!("Approximate: share counts differ between periods"));
    }
    if observation.first.value != observation.latest.value {
        ui.label(tr!(
            "First reported as {value}",
            value = figure(metric, observation.first.value)
        ));
    }
}

/// The filings, newest first, each opening on sec.gov.
fn filings(ui: &mut Ui, company: &CompanyFilings) {
    egui::ScrollArea::vertical()
        .id_salt("financials-filings")
        .auto_shrink([false, false])
        .show_rows(ui, ROW_HEIGHT, company.filings.len(), |ui, range| {
            for filing in &company.filings[range] {
                filing_row(ui, company, filing);
            }
        });
}

fn filing_row(ui: &mut Ui, company: &CompanyFilings, filing: &Filing) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::hover());
    ui.painter()
        .hline(rect.x_range(), rect.bottom(), (1.0, theme::separator()));
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(vec2(4.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    let cell = |ui: &mut Ui, width: f32, words: String, colour| {
        let (slot, _) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), Sense::hover());
        let galley = kit::galley(ui, &words, size::CALLOUT, kit::REGULAR, colour, width - 8.0);
        ui.painter().galley(
            pos2(slot.left(), slot.center().y - galley.size().y / 2.0),
            galley,
            colour,
        );
    };
    cell(&mut row, 104.0, date(filing.filed), theme::text_primary());
    cell(&mut row, 64.0, filing.form.clone(), theme::text_primary());
    let period = filing.period.map_or_else(|| "—".to_owned(), date);
    cell(&mut row, 104.0, period, theme::text_secondary());
    let about = (row.available_width() - 150.0).max(60.0);
    cell(
        &mut row,
        about,
        filing.description.clone(),
        theme::text_secondary(),
    );
    link(&mut row, tr!("Document"), filing.document_url(company.cik));
    row.add_space(12.0);
    link(&mut row, tr!("Exhibits"), filing.index_url(company.cik));
}

fn link(ui: &mut Ui, label: &str, url: String) {
    let response = ui
        .add(
            egui::Label::new(
                kit::text(label, size::CALLOUT, kit::REGULAR, theme::text_secondary()).underline(),
            )
            .sense(Sense::click()),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(&url);
    if response.clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::render_tests::{Screen, gallery_dir};
    use crate::ui::theme::{AppTheme, apply};
    use degenview_fundamentals::{Cik, Dataset, Slot, testing};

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
        let filing = Filing {
            accession: "0000320193-25-000079".into(),
            form: "10-K".into(),
            filed: "2025-10-31".parse().unwrap(),
            period: "2025-09-27".parse().ok(),
            accepted_ms: 0,
            document: "aapl.htm".into(),
            description: "10-K".into(),
            items: Vec::new(),
        };
        Snapshot {
            actions: Slot::default(),
            filings: slot(CompanyFilings {
                cik: Cik::new(320_193),
                name: "Apple Inc.".into(),
                industry: Some(("3571".into(), "Electronic Computers".into())),
                filings: vec![filing],
            }),
            facts: slot(testing::annual_facts(&concepts)),
        }
    }

    fn draw(screen: &mut Screen, state: &mut FinancialsState) -> egui::FullOutput {
        let snapshot = snapshot();
        let mut frame = |screen: &mut Screen| {
            screen.run(Vec::new(), |ui| {
                egui::Frame::new()
                    .fill(theme::chrome())
                    .inner_margin(egui::Margin::same(20))
                    .show(ui, |ui| show(ui, state, "AAPL", &snapshot));
            })
        };
        for _ in 0..3 {
            frame(screen);
        }
        frame(screen)
    }

    #[test]
    fn a_statement_shows_the_company_its_metrics_and_only_reported_periods() {
        let mut screen = Screen::new(vec2(920.0, 700.0));
        let mut state = FinancialsState::default();
        let output = draw(&mut screen, &mut state);
        let words = Screen::words(&output);
        let has = |text: &str| words.iter().any(|word| word == text);
        // Opened at the newest period, with the metric names still at the left.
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
            "2025",
            "Figures in USD",
            "Annual",
        ] {
            assert!(has(word), "{word}");
        }
        assert!(!has("Quarterly"), "only annual figures were reported");
        assert!(!has("Income taxes"), "no figures, no row");
    }

    /// Pictures to look at; written when `DEGENVIEW_GALLERY_DIR` is set.
    #[test]
    fn the_pages_draw_in_both_themes() {
        let _theme = crate::ui::theme::RestoreDefaultTheme;
        for (name, app_theme) in [("dark", AppTheme::Dark), ("light", AppTheme::Light)] {
            for (page, label) in [(Page::Income, "income"), (Page::Filings, "filings")] {
                let mut screen = Screen::new(vec2(920.0, 700.0));
                apply(&screen.ctx, app_theme);
                let mut state = FinancialsState {
                    page,
                    ..FinancialsState::default()
                };
                let output = draw(&mut screen, &mut state);
                if gallery_dir().is_some() {
                    screen.save(&format!("financials-{label}-{name}"), output);
                }
            }
        }
    }
}
