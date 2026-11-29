//! Views over the fundamentals service's data.

pub mod event_popover;
mod figures;
pub mod financials;
pub mod labels;
pub mod message;
#[cfg(test)]
pub(crate) mod sample;
pub mod summary;

use crate::i18n::datetime;
use crate::ui::kit::{self, size};
use crate::ui::theme;
use degenview_fundamentals::Day;
use eframe::egui::{self, Sense, Ui};

/// A calendar date as written in the interface language.
fn date(day: Day) -> String {
    let (year, month, day) = day.ymd();
    datetime::date(i64::from(year), i64::from(month), i64::from(day))
}

/// A gray, underlined link that opens `url`.
fn link(ui: &mut Ui, label: &str, url: &str) {
    let response = ui
        .add(
            egui::Label::new(
                kit::text(label, size::CALLOUT, kit::REGULAR, theme::text_secondary()).underline(),
            )
            .sense(Sense::click()),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(url);
    if response.clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
    }
}
