//! Markdown that tells a transcript's list it is not parsed yet. The text
//! library parses a text over 4 KB off the UI thread, so its first layout is
//! nearly empty; a list keeps the height it measured, and a scroll up into
//! that answer then lands near its top instead of moving by the scroll.
//!
//! What is parsed is kept too (`Kept`): the list no longer draws an answer
//! it measured until it comes into view, and GPUI drops the state of what is
//! not drawn. Parsed anew there, the answer was nearly empty for a few
//! frames, and a scroll meanwhile sent the list back to its end.

use std::cell::Cell;
use std::collections::VecDeque;

use gpui::{
    AnyElement, App, AppContext as _, Bounds, Element, ElementId, Entity, Global, GlobalElementId,
    InspectorElementId, IntoElement as _, LayoutId, ListState, Pixels, SharedString, Subscription,
    Window,
};
use gpui_component::text::{TextView, TextViewState};

/// Set when markdown is laid out before its text is parsed; read, and
/// cleared, by the list right after it lays out an item.
#[derive(Default)]
struct Unparsed(Cell<bool>);

impl Global for Unparsed {}

/// The most long texts kept parsed.
const KEPT: usize = 64;
/// The longest text the library parses at once, on the UI thread (its
/// `MAX_SYNC_FULL_REPLACE_BYTES`, gpui-base 0.12.0).
const PARSED_AT_ONCE: usize = 4 * 1024;

/// The library states of the long texts last drawn, by element, the latest
/// last.
#[derive(Default)]
struct Kept(VecDeque<(GlobalElementId, Entity<TextViewState>)>);

impl Global for Kept {}

/// A text's library state while it is drawn, telling its view of a parse.
struct Drawn {
    state: Entity<TextViewState>,
    _parsed: Subscription,
}

/// The library state for `text`, drawn anew by element `id`: the one kept,
/// parsed already, unless its text changed.
fn state_of(id: Option<&GlobalElementId>, text: &str, cx: &mut App) -> Entity<TextViewState> {
    let new = |cx: &mut App| cx.new(|cx| TextViewState::markdown(text, cx));
    let Some(id) = id.filter(|_| text.len() > PARSED_AT_ONCE) else {
        return new(cx);
    };
    let kept = &mut cx.default_global::<Kept>().0;
    let known = kept.iter().position(|(kept, _)| kept == id);
    let state = known
        .and_then(|ix| kept.remove(ix))
        .map(|(_, state)| state)
        .filter(|state| state.read(cx).rendered_text().source() == text)
        .unwrap_or_else(|| new(cx));
    let kept = &mut cx.default_global::<Kept>().0;
    kept.push_back((id.clone(), state.clone()));
    if kept.len() > KEPT {
        kept.pop_front();
    }
    state
}

/// Makes `state` keep an item's height only once its markdown is parsed: until
/// then the item is laid out again each frame, its library state kept alive.
pub(crate) fn wait_for_parse(state: &ListState) {
    state.set_item_measurement_readiness(|_, cx| {
        !cx.try_global::<Unparsed>()
            .is_some_and(|unparsed| unparsed.0.replace(false))
    });
}

/// Before a list lays out an item: what other text set is not this item's.
pub(crate) fn start_item(cx: &App) {
    if let Some(unparsed) = cx.try_global::<Unparsed>() {
        unparsed.0.set(false);
    }
}

/// `text` drawn by `view`, from a library state this element keeps.
pub(crate) struct Markdown {
    pub(crate) id: ElementId,
    pub(crate) text: SharedString,
    pub(crate) view: fn(TextView) -> TextView,
}

impl Element for Markdown {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, AnyElement) {
        let text = self.text.clone();
        let drawn = window.use_keyed_state("text", cx, |_, cx| {
            let state = state_of(id, &text, cx);
            Drawn {
                _parsed: cx.observe(&state, |_, _, cx| cx.notify()),
                state,
            }
        });
        let state = drawn.read(cx).state.clone();
        state.update(cx, |state, cx| state.set_text(&self.text, cx));
        if !self.text.is_empty() && state.read(cx).rendered_text().source().is_empty() {
            cx.default_global::<Unparsed>().0.set(true);
        }
        let mut view = (self.view)(TextView::new(&state)).into_any_element();
        (view.request_layout(window, cx), view)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        view: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) {
        view.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        view: &mut AnyElement,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        view.paint(window, cx);
    }
}
