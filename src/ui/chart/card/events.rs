//! Corporate event markers along the bottom of the price plot: where each lies this frame, and its
//! drawing. They are painted with the frame, so a picture of the chart has them too, and never
//! reach the price scale.

use super::ChartCard;
use super::frame::FrameData;
use super::view::View;
use crate::model::chart::events::{self, EventKind, Marker};
use crate::model::market::bucket::Calendar;
use crate::ui::{kit, theme};
use degenview_fundamentals::CorporateActions;
use eframe::egui::{self, Pos2, Rect, Stroke, Vec2, pos2};
use std::sync::Arc;

/// A marker's diameter.
const SIZE: f32 = 17.0;
/// Between stacked markers, and below the lowest.
const GAP: f32 = 3.0;
const LETTER_SIZE: f32 = 10.0;

/// One marker as drawn this frame.
pub(super) struct Placed {
    pub marker: Marker,
    pub rect: Rect,
}

impl ChartCard {
    /// Hands the card its security's corporate actions, or none for a market without any. The
    /// workspace sets them each frame.
    pub fn set_corporate_actions(&mut self, actions: Option<Arc<CorporateActions>>) {
        self.actions = actions;
    }

    /// The markers of the events in view, at the foot of `plot`.
    pub(super) fn event_markers(&self, data: &FrameData, view: &View, plot: Rect) -> Vec<Placed> {
        let (Some(actions), Some(timeframe)) = (self.actions.as_deref(), self.timeframe) else {
            return Vec::new();
        };
        let calendar = Calendar {
            grid: self.grid,
            timeframe,
        };
        // A replay has not reached what lies past its newest bar, and a constructed series has
        // no time slots to put it in.
        let future = self.series_cutoff.is_none() && data.constructed.is_none();
        let positioned = events::events(actions, self.appearance.canvas.events)
            .into_iter()
            .filter_map(|event| {
                let source = events::bar_of(event.day, data.candles, calendar, future)?;
                let bar = match data.constructed {
                    Some(built) => events::constructed_bar_of(source, &built.series.bars)?,
                    None => source,
                };
                let x = plot.left()
                    + view.slot_width * (bar as f32 - view.start as f32 + 0.5 + view.lead);
                (plot.left()..=plot.right())
                    .contains(&x)
                    .then_some((x, event))
            })
            .collect();
        events::arrange(positioned, SIZE)
            .into_iter()
            .map(|marker| {
                let y = plot.bottom() - GAP - SIZE / 2.0 - marker.row as f32 * (SIZE + GAP);
                Placed {
                    rect: Rect::from_center_size(pos2(marker.x, y), Vec2::splat(SIZE)),
                    marker,
                }
            })
            .collect()
    }

    pub(super) fn paint_event_markers(
        painter: &egui::Painter,
        markers: &[Placed],
        background: egui::Color32,
    ) {
        for placed in markers {
            paint_marker(
                painter,
                placed.marker.kind,
                placed.rect.center(),
                background,
            );
        }
    }
}

/// How much of the plot's bottom the markers take.
pub(super) fn strip_height(markers: &[Placed]) -> f32 {
    markers
        .iter()
        .map(|placed| placed.marker.row + 1)
        .max()
        .map_or(0.0, |rows| rows as f32 * (SIZE + GAP) + GAP)
}

pub(super) fn colour(kind: EventKind) -> egui::Color32 {
    match kind {
        EventKind::Dividend => theme::event_dividend(),
        EventKind::Split => theme::event_split(),
    }
}

/// The letter a marker carries: TradingView's, in every language.
pub(super) fn letter(kind: EventKind) -> &'static str {
    match kind {
        EventKind::Dividend => "D",
        EventKind::Split => "S",
    }
}

fn paint_marker(painter: &egui::Painter, kind: EventKind, centre: Pos2, background: egui::Color32) {
    let colour = colour(kind);
    let radius = SIZE / 2.0 - 0.75;
    // Opaque under the tint, so candles do not show through the letter.
    painter.circle_filled(centre, radius, background);
    painter.circle(
        centre,
        radius,
        theme::with_alpha(colour, 0.22),
        Stroke::new(1.5, colour),
    );
    let text = kit::galley_on(
        painter,
        letter(kind),
        LETTER_SIZE,
        kit::SEMIBOLD,
        colour,
        f32::INFINITY,
    );
    painter.galley(centre - text.size() / 2.0, text, colour);
}
