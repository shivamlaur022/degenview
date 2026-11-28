//! Corporate events on this tab's stock charts: handing each card its security's actions from the
//! shared service, and what the settings sheet says when they cannot be loaded.

use super::ChartWorkspace;
use crate::host::fundamentals::FundamentalsHost;
use crate::model::InstrumentId;
use crate::ui::ChartCard;
use degenview_fundamentals::{Error, Priority};
use eframe::egui;

impl ChartWorkspace {
    /// The service every window shares; without one (no folder to cache in) charts mark nothing.
    pub fn set_fundamentals(&mut self, host: Option<&FundamentalsHost>) {
        if self.fundamentals.is_none() {
            self.fundamentals = host.cloned();
        }
    }
}

/// Gives a card the actions of its market. Asks only while the chart marks something, so a chart
/// with every marker off costs no request.
pub(super) fn feed(
    host: Option<&FundamentalsHost>,
    ctx: &egui::Context,
    card: &mut ChartCard,
    instrument: &InstrumentId,
    focused: bool,
) {
    let priority = if focused {
        Priority::Interactive
    } else {
        Priority::Visible
    };
    let actions = host
        .filter(|_| card.appearance().canvas.events.any())
        .and_then(|host| host.view(ctx, instrument, priority))
        .and_then(|snapshot| snapshot.actions)
        .map(|dataset| dataset.value);
    card.set_corporate_actions(actions);
}

/// Why `instrument`'s events could not be loaded, for the page that explains it.
pub(super) fn load_error(
    host: Option<&FundamentalsHost>,
    ctx: &egui::Context,
    instrument: &InstrumentId,
) -> Option<Error> {
    host?.view(ctx, instrument, Priority::Interactive)?.error
}
