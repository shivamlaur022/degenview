//! What a dividend or split marker says when pointed at: every event it stands for, newest first.

use crate::i18n::{datetime, tr, tr_n};
use crate::model::chart::events::{EventKind, EventRef, text};
use crate::ui::{kit, theme};
use degenview_fundamentals::{CashCharacter, CorporateActions, Day, Dividend, Payment, Split};
use eframe::egui::{Align, Layout, Ui};

/// How wide the popover is.
pub const WIDTH: f32 = 248.0;
/// Its inner margin.
pub const PADDING: i8 = 12;
/// The most events one popover spells out. A marker holds more only zoomed far out; zooming in
/// separates them.
const MAX_SHOWN: usize = 3;

/// The body for a marker's `events`. `newest_bar` is the New York date of the chart's last bar:
/// an event after it is still to come.
pub fn body(ui: &mut Ui, actions: &CorporateActions, events: &[EventRef], newest_bar: Day) {
    for (at, event) in events.iter().rev().take(MAX_SHOWN).enumerate() {
        if at > 0 {
            ui.add_space(8.0);
            kit::divider(ui);
            ui.add_space(8.0);
        }
        let upcoming = event.day > newest_bar;
        match event.kind {
            EventKind::Dividend => {
                if let Some(dividend) = actions.dividends.get(event.index) {
                    title(ui, tr!("Dividend"), upcoming);
                    self::dividend(ui, dividend);
                }
            }
            EventKind::Split => {
                if let Some(split) = actions.splits.get(event.index) {
                    title(ui, tr!("Split"), upcoming);
                    self::split(ui, split);
                }
            }
        }
    }
    let earlier = events.len().saturating_sub(MAX_SHOWN);
    if earlier > 0 {
        ui.add_space(6.0);
        ui.label(kit::text(
            tr_n!(
                earlier,
                "One earlier event. Zoom in to see it on its own.",
                "{count} earlier events. Zoom in to separate them."
            ),
            kit::size::SUBHEADLINE,
            kit::REGULAR,
            theme::text_secondary(),
        ));
    }
}

fn title(ui: &mut Ui, name: &str, upcoming: bool) {
    ui.horizontal(|ui| {
        ui.label(kit::text(
            name,
            kit::size::HEADLINE,
            kit::SEMIBOLD,
            theme::text_primary(),
        ));
        if upcoming {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(kit::text(
                    tr!("Upcoming"),
                    kit::size::SUBHEADLINE,
                    kit::REGULAR,
                    theme::text_secondary(),
                ));
            });
        }
    });
    ui.add_space(6.0);
}

fn row(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(kit::text(
            label,
            kit::size::CALLOUT,
            kit::REGULAR,
            theme::text_secondary(),
        ));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(kit::text(
                value,
                kit::size::CALLOUT,
                kit::MEDIUM,
                theme::text_primary(),
            ));
        });
    });
    ui.add_space(3.0);
}

fn date(day: Day) -> String {
    let (year, month, day) = day.ymd();
    datetime::date(i64::from(year), i64::from(month), i64::from(day))
}

/// A date the provider may not have given.
fn optional(day: Option<Day>) -> String {
    day.map_or_else(not_provided, date)
}

fn not_provided() -> String {
    tr!("Not provided").to_owned()
}

fn dividend(ui: &mut Ui, dividend: &Dividend) {
    let (amount, kind) = match &dividend.payment {
        Payment::Cash {
            amount,
            currency,
            special,
            character,
        } => {
            let amount = match currency {
                Some(currency) => format!("{} {currency}", text::amount(*amount)),
                None => text::amount(*amount),
            };
            let kind = match (character, special) {
                (CashCharacter::ReturnOfCapital, _) => tr!("Return of capital"),
                (CashCharacter::Interest, _) => tr!("Interest"),
                (CashCharacter::Dividend, true) => tr!("Special cash dividend"),
                (CashCharacter::Dividend, false) => tr!("Cash dividend"),
            };
            (amount, kind)
        }
        Payment::Stock { shares_per_share } => (
            tr!(
                "{shares} shares per share",
                shares = text::amount(*shares_per_share)
            ),
            tr!("Stock dividend"),
        ),
    };
    row(ui, tr!("Amount"), &amount);
    row(ui, tr!("Type"), kind);
    row(ui, tr!("Ex-dividend date"), &date(dividend.ex_date));
    // Alpaca's corporate actions carry no declaration date.
    row(ui, tr!("Declaration date"), &not_provided());
    row(ui, tr!("Record date"), &optional(dividend.record_date));
    row(ui, tr!("Payment date"), &optional(dividend.payable_date));
}

fn split(ui: &mut Ui, split: &Split) {
    row(
        ui,
        tr!("Ratio"),
        &text::ratio(split.old_shares, split.new_shares),
    );
    let kind = if split.is_reverse() {
        tr!("Reverse split")
    } else {
        tr!("Forward split")
    };
    row(ui, tr!("Type"), kind);
    row(ui, tr!("Effective date"), &date(split.ex_date));
    row(ui, tr!("Announcement date"), &not_provided());
}
