//! The Financials window: one, for whichever stock was last asked about.

use crate::host::fundamentals::FundamentalsHost;
use crate::i18n::tr;
use crate::lock::lock;
use crate::model::InstrumentId;
use crate::ui::fundamentals::financials::{self, FinancialsState};
use degenview_fundamentals::{Part, Priority};
use eframe::egui;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Shown {
    instrument: Option<InstrumentId>,
    view: FinancialsState,
}

/// A cheap handle; clones are the same window.
#[derive(Clone, Default)]
pub(super) struct FinancialsWindow {
    shown: Arc<Mutex<Shown>>,
}

fn viewport_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("degenview-financials")
}

impl FinancialsWindow {
    /// Shows `instrument`'s financials, bringing the window forward if it is already open.
    pub(super) fn open(&self, ctx: &egui::Context, instrument: InstrumentId) {
        let mut shown = lock(&self.shown);
        if shown.instrument.as_ref() != Some(&instrument) {
            shown.view.reset();
            shown.instrument = Some(instrument);
        }
        drop(shown);
        ctx.send_viewport_cmd_to(viewport_id(), egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    /// Keeps the window up while a stock is chosen.
    pub(super) fn sync_viewport(&self, ctx: &egui::Context, host: Option<&FundamentalsHost>) {
        let (Some(host), Some(symbol)) = (
            host,
            lock(&self.shown)
                .instrument
                .as_ref()
                .map(|instrument| instrument.symbol.clone()),
        ) else {
            return;
        };
        let builder = crate::ui::window::chrome::branded(
            egui::ViewportBuilder::default()
                .with_title(tr!("{symbol} financials", symbol = symbol))
                .with_inner_size([920.0, 700.0])
                .with_min_inner_size([640.0, 480.0]),
        );
        let (window, host) = (self.clone(), host.clone());
        ctx.show_viewport_deferred(viewport_id(), builder, move |ui, _class| {
            window.show(ui, &host);
        });
    }

    fn show(&self, ui: &mut egui::Ui, host: &FundamentalsHost) {
        let mut shown = lock(&self.shown);
        if ui.input(|input| input.viewport().close_requested()) {
            shown.instrument = None;
            return;
        }
        let Shown { instrument, view } = &mut *shown;
        let Some(instrument) = instrument else {
            return;
        };
        let snapshot = host.view(
            ui.ctx(),
            instrument,
            &[Part::Filings, Part::Facts],
            Priority::Interactive,
        );
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(crate::ui::theme::chrome())
                    .inner_margin(egui::Margin::same(20)),
            )
            .show(ui, |ui| {
                if let Some(snapshot) = &snapshot {
                    financials::show(ui, view, &instrument.symbol, snapshot);
                }
            });
    }
}
