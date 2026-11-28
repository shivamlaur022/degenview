//! The points of the script a chart marks (the selected one, or the one whose settings are up),
//! and dragging one to a new time or price. The drag shows where the point would go; the script
//! takes it on release, so a drag is one change however far it went.

use super::super::scripts;
use super::super::*;
use super::markers::{HANDLE, Surface};
use crate::model::MagnetMode;
use crate::pine::inputs::points::PointValue;
use eframe::egui::{CursorIcon, Key, Modifiers, PointerButton};

/// How far (points) from a line or a handle the pointer takes it.
const REACH: f32 = 4.0;

/// A point moved to a new place by the user.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointMove {
    pub instance: u64,
    /// The point's place among the script's points.
    pub index: usize,
    pub time_ms: i64,
    pub price: f64,
}

#[derive(Clone, Copy, Debug)]
pub(in crate::ui::chart::card) struct MarkerDrag {
    instance: u64,
    index: usize,
    value: PointValue,
    /// Esc let the point go: it stays where it was though the button is still down.
    cancelled: bool,
}

/// The marked script's points and where they are drawn.
struct Marked {
    instance: u64,
    surface: Surface,
    points: Vec<PointValue>,
}

impl ChartCard {
    /// The script whose points show: the card draws them and lets them be dragged.
    pub fn set_marked_script(&mut self, instance: Option<u64>) {
        self.marked = instance;
        if self.marker_drag.map(|drag| drag.instance) != instance {
            self.marker_drag = None;
        }
    }

    pub fn take_point_moves(&mut self) -> Vec<PointMove> {
        std::mem::take(&mut self.point_moves)
    }

    pub(in crate::ui::chart::card) fn marker_claims_drag(&self) -> bool {
        self.marker_drag.is_some()
    }

    fn marked(&self, layout: &frame::FrameLayout, view: &View) -> Option<Marked> {
        let id = self.marked?;
        // While points are being picked only the picked ones show.
        if self.setup.pick.is_some() {
            return None;
        }
        let instance = self
            .instances
            .iter()
            .find(|instance| instance.id == id && instance.visible)?;
        let declaration = self.declaration(&instance.source);
        let values = instance.input_values();
        let points: Vec<PointValue> = declaration
            .points
            .iter()
            .map(|point| point.value(&declaration.schema, &values))
            .collect();
        if points.is_empty() {
            return None;
        }
        // A script with its own pane has its points there; until it has run it has none.
        let pane = layout.pane_outputs.iter().position(|(pane, _)| *pane == id);
        let surface = match pane {
            Some(index) => {
                let rect = *layout.pane_rects.get(index)?;
                let plot = scripts::pane_plot(layout.plot, rect);
                let shown = view.end.saturating_sub(view.start);
                let scale = scripts::pane_scale(layout.pane_outputs[index].1, shown, plot);
                Surface { rect: plot, scale }
            }
            None if declaration.overlay && layout.main_visible => Surface {
                rect: self.below_header(layout.plot),
                scale: view.scale.clone(),
            },
            None => return None,
        };
        Some(Marked {
            instance: id,
            surface,
            points,
        })
    }

    /// Takes the pointer over a marked point before the chart does, so dragging one never pans.
    /// Returns whether Esc was spent letting a dragged point go.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::ui::chart::card) fn handle_markers(
        &mut self,
        ui: &mut egui::Ui,
        chart: &Response,
        layout: &frame::FrameLayout,
        view: &View,
        projection: &Projection,
        magnet: MagnetMode,
        allowed: bool,
    ) -> bool {
        let Some(marked) = allowed.then(|| self.marked(layout, view)).flatten() else {
            self.marker_drag = None;
            return false;
        };
        let mut escaped = false;
        if self.marker_drag.is_some_and(|drag| !drag.cancelled)
            && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape))
        {
            if let Some(drag) = &mut self.marker_drag {
                drag.cancelled = true;
            }
            escaped = true;
        }
        // Handles of whole points go last: they lie over the lines.
        let mut order: Vec<usize> = (0..marked.points.len()).collect();
        order.sort_by_key(|index| {
            let point = marked.points[*index];
            point.time_ms.is_some() && point.price.is_some()
        });
        for index in order {
            let point = marked.points[index];
            let rect = marked.surface.rect;
            let x = point.time_ms.map(|time_ms| projection.x(time_ms));
            let y = point.price.map(|price| marked.surface.scale.y(price));
            let (area, cursor) = match (x, y) {
                (Some(x), Some(y)) => (
                    Rect::from_center_size(Pos2::new(x, y), Vec2::splat(2.0 * (HANDLE + REACH))),
                    CursorIcon::Grab,
                ),
                (Some(x), None) => (
                    Rect::from_x_y_ranges(x - REACH..=x + REACH, rect.y_range()),
                    CursorIcon::ResizeHorizontal,
                ),
                (None, Some(y)) => (
                    Rect::from_x_y_ranges(rect.x_range(), y - REACH..=y + REACH),
                    CursorIcon::ResizeVertical,
                ),
                (None, None) => continue,
            };
            // A point being dragged is followed wherever it stood: the view can carry its old place
            // off the plot before the button is let go, and the drag still has to end.
            let dragged = self
                .marker_drag
                .is_some_and(|drag| drag.instance == marked.instance && drag.index == index);
            let area = match area.intersect(rect) {
                area if area.is_positive() => area,
                _ if dragged => Rect::from_min_size(rect.min, Vec2::ZERO),
                _ => continue,
            };
            let id = chart.id.with(("script-point", marked.instance, index));
            let response = ui
                .interact(area, id, egui::Sense::drag())
                .on_hover_and_drag_cursor(cursor);
            if response.drag_started_by(PointerButton::Primary) {
                self.marker_drag = Some(MarkerDrag {
                    instance: marked.instance,
                    index,
                    value: point,
                    cancelled: false,
                });
            }
            let Some(drag) = self
                .marker_drag
                .filter(|drag| drag.instance == marked.instance && drag.index == index)
            else {
                continue;
            };
            if let Some(at) = response.interact_pointer_pos() {
                let on_price_chart = !layout
                    .pane_outputs
                    .iter()
                    .any(|(pane, _)| *pane == marked.instance);
                let magnet = if on_price_chart {
                    magnet.inverted(ui.input(|input| input.modifiers.command))
                } else {
                    MagnetMode::Off
                };
                let (anchor, snapped) = projection.bar_anchor(at, magnet);
                let price = if snapped {
                    anchor.price
                } else {
                    self.appearance
                        .price_format()
                        .picked(marked.surface.scale.price(at.y))
                };
                let moved = PointValue {
                    time_ms: point.time_ms.map(|_| anchor.time_ms),
                    price: point
                        .price
                        .map(|held| if price.is_finite() { price } else { held }),
                };
                self.marker_drag = Some(MarkerDrag {
                    value: moved,
                    ..drag
                });
            }
            if response.drag_stopped() {
                let drag = self.marker_drag.take();
                if let Some(drag) = drag.filter(|drag| !drag.cancelled && drag.value != point) {
                    self.point_moves.push(PointMove {
                        instance: drag.instance,
                        index,
                        time_ms: drag.value.time_ms.unwrap_or_default(),
                        price: drag.value.price.unwrap_or_default(),
                    });
                }
            }
        }
        escaped
    }

    pub(in crate::ui::chart::card) fn paint_markers(
        &self,
        painter: &egui::Painter,
        layout: &frame::FrameLayout,
        view: &View,
        projection: &Projection,
    ) {
        let Some(marked) = self.marked(layout, view) else {
            return;
        };
        for (index, point) in marked.points.iter().enumerate() {
            let shown = self
                .marker_drag
                .filter(|drag| !drag.cancelled && drag.index == index)
                .map_or(*point, |drag| drag.value);
            self.paint_point(painter, &marked.surface, projection, layout, shown);
        }
    }
}
