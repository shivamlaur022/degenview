//! The security's dividends: the year's total, how often and how they grew, and every one.

use super::{Input, percent, waiting};
use crate::i18n::tr;
use crate::model::chart::events::text;
use crate::model::financials::dividends;
use crate::ui::fundamentals::{date, labels};
use crate::ui::icons::Icon;
use crate::ui::kit::{self, column_chart, size};
use crate::ui::theme;
use degenview_fundamentals::{CashCharacter, Dividend, Payment};
use eframe::egui::{self, Align2, FontId, Sense, Ui, pos2, vec2};

const ROW_HEIGHT: f32 = 30.0;
const CHART_HEIGHT: f32 = 150.0;
const CHART_YEARS: usize = 12;

fn fact(ui: &mut Ui, name: &str, value: String) {
    ui.vertical(|ui| {
        ui.label(kit::text(
            name,
            size::SUBHEADLINE,
            kit::REGULAR,
            theme::text_secondary(),
        ));
        ui.label(kit::text(value, 17.0, kit::SEMIBOLD, theme::text_primary()));
    });
    ui.add_space(28.0);
}

pub(super) fn show(ui: &mut Ui, input: &Input) {
    let slot = &input.snapshot.actions;
    let Some(actions) = slot.data.as_ref().map(|d| d.value.clone()) else {
        waiting(ui, slot.loading, slot.error.as_ref());
        return;
    };
    if actions.dividends.is_empty() {
        kit::empty_state(
            ui,
            ui.available_rect_before_wrap(),
            Icon::Banknote,
            tr!("No dividends"),
            tr!("Alpaca lists no dividend for this security."),
        );
        return;
    }
    let summary = dividends::summary(&actions, input.today);
    ui.horizontal_top(|ui| {
        fact(
            ui,
            tr!("Last 12 months, per share"),
            text::amount(summary.last_year),
        );
        if let Some((price, _)) = input.price.filter(|(price, _)| *price > 0.0) {
            fact(
                ui,
                tr!("Dividend yield"),
                format!("{:.2}%", summary.last_year / price * 100.0),
            );
        }
        if let Some(frequency) = summary.frequency {
            fact(
                ui,
                tr!("Frequency"),
                labels::frequency(frequency).to_owned(),
            );
        }
        if let Some(growth) = summary.growth {
            fact(ui, tr!("Growth, last full year"), percent(growth));
        }
        if let Some(next) = &summary.next {
            fact(ui, tr!("Next ex-dividend date"), date(next.ex_date));
        }
    });
    ui.add_space(12.0);
    let years = &summary.by_year[summary.by_year.len().saturating_sub(CHART_YEARS)..];
    if !years.is_empty() {
        ui.label(kit::text(
            tr!("Regular dividends per share by year"),
            size::HEADLINE,
            kit::SEMIBOLD,
            theme::text_primary(),
        ));
        let columns: Vec<column_chart::Column> = years
            .iter()
            .map(|(year, total)| column_chart::Column {
                label: year.to_string(),
                value: Some(*total),
                text: text::amount(*total),
            })
            .collect();
        column_chart::show(ui, &columns, CHART_HEIGHT, theme::UP);
        ui.add_space(10.0);
    }
    heading(ui);
    let newest_first: Vec<&Dividend> = actions.dividends.iter().rev().collect();
    egui::ScrollArea::vertical()
        .id_salt("financials-dividends")
        .auto_shrink([false, false])
        .show_rows(ui, ROW_HEIGHT, newest_first.len(), |ui, range| {
            for dividend in &newest_first[range] {
                row(ui, dividend);
            }
        });
}

const COLUMNS: [f32; 4] = [0.0, 130.0, 360.0, 400.0];

fn cells(ui: &mut Ui, height: f32, words: [String; 4], size: f32, colour: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    for (index, word) in words.into_iter().enumerate() {
        let align = if index == 2 {
            Align2::RIGHT_CENTER
        } else {
            Align2::LEFT_CENTER
        };
        ui.painter().text(
            pos2(rect.left() + COLUMNS[index], rect.center().y),
            align,
            word,
            FontId::proportional(size),
            colour,
        );
    }
    ui.painter()
        .hline(rect.x_range(), rect.bottom(), (1.0, theme::separator()));
}

fn heading(ui: &mut Ui) {
    let titles = [
        tr!("Ex-dividend date"),
        tr!("Payment date"),
        tr!("Amount"),
        tr!("Type"),
    ];
    cells(
        ui,
        22.0,
        titles.map(str::to_owned),
        size::SUBHEADLINE,
        theme::text_tertiary(),
    );
}

fn row(ui: &mut Ui, dividend: &Dividend) {
    let (amount, kind) = match &dividend.payment {
        Payment::Cash {
            amount,
            special,
            character,
            ..
        } => (
            text::amount(*amount),
            match (character, special) {
                (CashCharacter::ReturnOfCapital, _) => tr!("Return of capital"),
                (CashCharacter::Interest, _) => tr!("Interest"),
                (CashCharacter::Dividend, true) => tr!("Special cash dividend"),
                (CashCharacter::Dividend, false) => tr!("Cash dividend"),
            },
        ),
        Payment::Stock { shares_per_share } => (
            tr!(
                "{shares} shares per share",
                shares = text::amount(*shares_per_share)
            ),
            tr!("Stock dividend"),
        ),
    };
    cells(
        ui,
        ROW_HEIGHT,
        [
            date(dividend.ex_date),
            dividend.payable_date.map_or_else(|| "—".to_owned(), date),
            amount,
            kind.to_owned(),
        ],
        size::CALLOUT,
        theme::text_primary(),
    );
}
