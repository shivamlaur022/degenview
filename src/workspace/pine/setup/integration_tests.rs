//! Setting a script up through the drawn workspace: real clicks and keys on the whole window.

use super::*;
use crate::host::paper::PaperHost;
use crate::model::pine::command::NewScript;
use crate::model::{DataSource, Kline};
use crate::pine::compiler::program::InputValue;
use crate::store::{SharedStore, Store};
use crate::ui::chart::indicator_strip::Kind;
use crate::ui::render_tests::{Screen, gallery_dir};
use crate::workspace::test_support::empty_workspace;
use eframe::egui::{Event, FullOutput, Key, Modifiers, PointerButton, Pos2, vec2};
use std::sync::{Arc, Mutex};

const HOUR: i64 = 3_600_000;
/// A point inside the one chart's plot, and others beside it.
const PLOT: Pos2 = Pos2::new(560.0, 360.0);

const RANGE: &str = "//@version=6
indicator(\"Fixed Range\", overlay = true)
from = input.time(0, \"Start time\", inline = \"start\", confirm = true)
low = input.price(0, \"Start price\", inline = \"start\", confirm = true)
until = input.time(0, \"End time\", confirm = true)
plot(close)";

const PANE: &str = "//@version=6
indicator(\"Oscillator\")
level = input.price(50, \"Level\", confirm = true)
length = input.int(14, \"Length\", confirm = true)
plot(close)";

fn candles() -> Vec<Kline> {
    (0..300)
        .map(|index| {
            let close = 100.0 + (index as f64 * 0.31).sin() * 8.0 + index as f64 * 0.05;
            Kline {
                open_time: index as i64 * HOUR,
                close_time: (index as i64 + 1) * HOUR - 1,
                open: close - 0.6,
                high: close + 1.2,
                low: close - 1.6,
                close,
                volume: 10.0,
            }
        })
        .collect()
}

struct Window {
    screen: Screen,
    workspace: ChartWorkspace,
    paper: Arc<Mutex<PaperHost>>,
    chart: u64,
    pointer: Pos2,
    last: FullOutput,
}

impl Window {
    fn new() -> Self {
        let screen = Screen::new(vec2(1200.0, 720.0));
        let mut workspace = empty_workspace(21);
        // A source without a live stream, so no real price joins the test's candles.
        let btc = InstrumentId::new(DataSource::Coinbase, "BTC-USD");
        let chart = workspace.add_chart_for(&btc, &screen.ctx).chart_id;
        // These candles are the market: what the new chart set out to fetch is never taken in.
        workspace.charts[0].inbox = None;
        workspace.charts[0].candles = candles();
        workspace.charts[0].loading = false;
        let store: SharedStore = Arc::new(Mutex::new(Store::open_in_memory().expect("store")));
        let mut window = Self {
            screen,
            workspace,
            paper: Arc::new(Mutex::new(PaperHost::load(store))),
            chart,
            pointer: PLOT,
            last: FullOutput::default(),
        };
        window.settle();
        window
    }

    fn frame(&mut self, events: Vec<Event>) {
        let (workspace, paper) = (&mut self.workspace, &self.paper);
        self.last = self.screen.run(events, |ui| {
            workspace.ui(ui, paper);
        });
    }

    fn settle(&mut self) {
        for _ in 0..4 {
            self.frame(Vec::new());
        }
    }

    fn hover(&mut self, at: Pos2) {
        self.pointer = at;
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(Vec::new());
    }

    fn button(&mut self, pressed: bool) {
        self.frame(vec![Event::PointerButton {
            pos: self.pointer,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }

    fn click(&mut self, at: Pos2) {
        self.hover(at);
        self.button(true);
        self.button(false);
        self.settle();
    }

    fn escape(&mut self) {
        self.frame(vec![Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
        self.settle();
    }

    fn add(&mut self, source: &str) {
        let outcome = self
            .workspace
            .add_script(self.chart, NewScript::new(None, "Script", source));
        assert!(matches!(outcome, AddOutcome::AwaitingInputs(_)));
        self.settle();
    }

    fn scripts(&self) -> &[PineInstance] {
        self.workspace.charts[0].chart.pine_instances()
    }

    fn shows(&self, words: &str) -> bool {
        Screen::words(&self.last)
            .iter()
            .any(|text| text.contains(words))
    }

    fn picture(&mut self, name: &str) {
        if gallery_dir().is_some() {
            let output = std::mem::take(&mut self.last);
            self.screen.save(name, output);
            self.frame(Vec::new());
        }
    }
}

#[test]
fn clicks_on_the_chart_set_the_points_and_add_the_script() {
    let mut window = Window::new();
    window.add(RANGE);
    assert!(window.shows("Set the “start” time and price for “Fixed Range”"));
    window.hover(PLOT);
    window.picture("pick-1-pair");

    window.click(PLOT);
    assert!(window.scripts().is_empty());
    assert!(window.shows("Set the “End time” time for “Fixed Range”"));
    window.hover(PLOT + vec2(220.0, -60.0));
    window.picture("pick-2-time");

    window.click(PLOT + vec2(220.0, -60.0));
    let inputs = window.scripts()[0].input_values();
    let (InputValue::Int(from), InputValue::Int(until)) = (&inputs["from"], &inputs["until"])
    else {
        panic!("{inputs:?}");
    };
    assert!(from < until, "the second click was further right");
    assert!(matches!(inputs["low"], InputValue::Float(price) if price > 0.0));
    assert!(!window.shows("Set the"), "the prompt is gone");

    // Selected from its chip, the script shows its points to drag.
    window
        .workspace
        .select_indicator(window.chart, Kind::Script(window.scripts()[0].id));
    window.settle();
    window.hover(Pos2::new(120.0, 640.0));
    window.picture("markers");
    window.escape();
    assert_eq!(window.workspace.marked_script(window.chart), None);
}

#[test]
fn escape_takes_a_script_off_before_it_was_added() {
    let mut window = Window::new();
    window.add(RANGE);
    window.click(PLOT);
    window.escape();
    assert!(window.scripts().is_empty());
    assert!(!window.shows("Set the"));
}

#[test]
fn a_pane_script_is_read_from_the_price_chart_and_confirmed_in_the_sheet() {
    let mut window = Window::new();
    window.add(PANE);
    // Over the empty pane the column follows the pointer, though a click there answers nothing.
    window.hover(Pos2::new(PLOT.x, 640.0));
    window.picture("pick-3-over-empty-pane");
    assert!(window.shows("Click the price chart above"));
    window.click(Pos2::new(PLOT.x, 640.0));
    assert!(!window.shows("Confirm Inputs"));
    window.hover(PLOT - vec2(0.0, 120.0));
    window.picture("pick-3-pane-price");
    window.click(PLOT - vec2(0.0, 120.0));
    assert!(window.shows("Confirm Inputs"));
    assert!(window.shows("Length"));
    window.picture("confirm-inputs");
    assert!(window.scripts().is_empty());
    window.escape();
    assert!(window.scripts().is_empty());
    assert!(!window.shows("Confirm Inputs"));
}
