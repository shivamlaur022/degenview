//! The company's filings, newest first, each opening on sec.gov.

use crate::i18n::tr;
use crate::ui::fundamentals::{date, link};
use crate::ui::kit::{self, size};
use crate::ui::theme;
use degenview_fundamentals::{CompanyFilings, Filing};
use eframe::egui::{self, Align, Layout, Sense, Ui, pos2, vec2};

const ROW_HEIGHT: f32 = 38.0;

/// The filings, newest first, each opening on sec.gov.
pub(super) fn show(ui: &mut Ui, company: &CompanyFilings) {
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
    link(&mut row, tr!("Document"), &filing.document_url(company.cik));
    row.add_space(12.0);
    link(&mut row, tr!("Exhibits"), &filing.index_url(company.cik));
}
