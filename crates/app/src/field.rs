//! A field of one line to type into: a caret that moves and blinks, a selection, the
//! clipboard, and whatever the system composes characters with (docs/decisions/0064).
//!
//! After GPUI's own example of one (`examples/input.rs`). The text is the field's; GPUI's
//! input handler is told where things are, for the system's input methods to work on it.

use crate::theme;
use gpui::{
    App, Bounds, ClipboardItem, ContentMask, Context, ElementId, ElementInputHandler, Entity,
    EntityInputHandler, EventEmitter, FocusHandle, GlobalElementId, InspectorElementId, KeyBinding,
    LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point,
    ShapedLine, SharedString, Style, Task, TextAlign, TextRun, UTF16Selection, UnderlineStyle,
    Window, actions, div, fill, point, prelude::*, px, relative, rgb, rgba, size,
};
use std::{ops::Range, time::Duration};
use unicode_segmentation::UnicodeSegmentation as _;

actions!(
    field,
    [
        Backspace,
        Delete,
        DeleteWord,
        Left,
        Right,
        SelectLeft,
        SelectRight,
        WordLeft,
        WordRight,
        SelectWordLeft,
        SelectWordRight,
        Home,
        End,
        SelectHome,
        SelectEnd,
        SelectAll,
        Copy,
        Cut,
        Paste,
        DeleteToStart
    ]
);

/// The key context of a field that has the keys.
pub const CONTEXT: &str = "TextField";
/// What stands for each character of a text that is not to be read, such as a password.
const DOT: &str = "•";
/// How long the caret shows and how long it does not, in turn.
const BLINK: Duration = Duration::from_millis(530);

/// The keys of a field. Up and down are not among them: a field has one line, and they go
/// on to whatever is around it.
pub fn bind_keys(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, context),
        KeyBinding::new("shift-backspace", Backspace, context),
        KeyBinding::new("delete", Delete, context),
        KeyBinding::new("left", Left, context),
        KeyBinding::new("right", Right, context),
        KeyBinding::new("shift-left", SelectLeft, context),
        KeyBinding::new("shift-right", SelectRight, context),
        KeyBinding::new("home", Home, context),
        KeyBinding::new("end", End, context),
        KeyBinding::new("shift-home", SelectHome, context),
        KeyBinding::new("shift-end", SelectEnd, context),
    ]);
    // By words: with option on a Mac, with control elsewhere.
    let [erase, left, right, select_left, select_right] = if cfg!(target_os = "macos") {
        [
            "alt-backspace",
            "alt-left",
            "alt-right",
            "alt-shift-left",
            "alt-shift-right",
        ]
    } else {
        [
            "ctrl-backspace",
            "ctrl-left",
            "ctrl-right",
            "ctrl-shift-left",
            "ctrl-shift-right",
        ]
    };
    cx.bind_keys([
        KeyBinding::new(erase, DeleteWord, context),
        KeyBinding::new(left, WordLeft, context),
        KeyBinding::new(right, WordRight, context),
        KeyBinding::new(select_left, SelectWordLeft, context),
        KeyBinding::new(select_right, SelectWordRight, context),
    ]);
    // What goes with a letter: command on a Mac, control elsewhere. A page cannot tell which
    // it is on, and takes both.
    const COMMAND: [&str; 4] = ["cmd-a", "cmd-c", "cmd-x", "cmd-v"];
    const CONTROL: [&str; 4] = ["ctrl-a", "ctrl-c", "ctrl-x", "ctrl-v"];
    let with: &[[&str; 4]] = if cfg!(target_arch = "wasm32") {
        &[COMMAND, CONTROL]
    } else if cfg!(target_os = "macos") {
        &[COMMAND]
    } else {
        &[CONTROL]
    };
    for [all, copy, cut, paste] in with.iter().copied() {
        cx.bind_keys([
            KeyBinding::new(all, SelectAll, context),
            KeyBinding::new(copy, Copy, context),
            KeyBinding::new(cut, Cut, context),
        ]);
        // A browser hands over what is pasted by itself, as long as nothing here takes the
        // key, and lets nobody ask for it.
        if cfg!(not(target_arch = "wasm32")) {
            cx.bind_keys([KeyBinding::new(paste, Paste, context)]);
        }
    }
    // A Mac's own ways to the ends of a line.
    if cfg!(target_os = "macos") {
        cx.bind_keys([
            KeyBinding::new("cmd-left", Home, context),
            KeyBinding::new("cmd-right", End, context),
            KeyBinding::new("cmd-shift-left", SelectHome, context),
            KeyBinding::new("cmd-shift-right", SelectEnd, context),
            KeyBinding::new("cmd-backspace", DeleteToStart, context),
        ]);
    }
}

/// The text of a field was changed by whoever is at it.
pub struct Changed;

impl EventEmitter<Changed> for TextField {}

pub struct TextField {
    focus: FocusHandle,
    text: String,
    /// What is selected, in bytes of the text: empty where the caret stands alone.
    selected: Range<usize>,
    /// The caret is at the start of what is selected, not at its end.
    reversed: bool,
    /// What an input method is still putting together.
    marked: Option<Range<usize>>,
    /// Shown while there is no text: what the text is to look like.
    like: SharedString,
    /// Not to be read: a dot for each character, unless [`Self::revealed`].
    secret: bool,
    revealed: bool,
    /// Takes nothing for now, neither keys nor the pointer.
    off: bool,
    /// The caret shows though the keys are elsewhere, as on a board of keys on screen.
    held: bool,
    /// How it was drawn last, for the pointer and the input methods to find places in it.
    line: Option<ShapedLine>,
    bounds: Option<Bounds<Pixels>>,
    /// How far the text is moved to the left, for the caret to stay in sight.
    scrolled: Pixels,
    /// The pointer is held down and selects.
    selecting: bool,
    /// The caret is in the half of its blinking where it shows.
    caret: bool,
    blink: Option<Task<()>>,
    /// The system was told of the text as it is.
    told: bool,
}

impl TextField {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            text: String::new(),
            selected: 0..0,
            reversed: false,
            marked: None,
            like: SharedString::default(),
            secret: false,
            revealed: false,
            off: false,
            held: false,
            line: None,
            bounds: None,
            scrolled: px(0.),
            selecting: false,
            caret: true,
            blink: None,
            told: true,
        }
    }

    /// With something shown while it is empty.
    pub fn like(mut self, like: &'static str) -> Self {
        self.like = like.into();
        self
    }

    /// Not to be read by whoever looks on: a password.
    pub fn secret(mut self) -> Self {
        self.secret = true;
        self
    }

    pub fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Puts `text` in, the caret after it. Nobody is told that it changed: whoever calls
    /// knows.
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.text = one_line(text);
        self.selected = self.text.len()..self.text.len();
        (self.reversed, self.marked, self.told) = (false, None, false);
        cx.notify();
    }

    /// Takes the text out and leaves the field empty.
    pub fn take(&mut self, cx: &mut Context<Self>) -> String {
        let text = std::mem::take(&mut self.text);
        self.set_text("", cx);
        text
    }

    /// Types `text` where the caret is, in place of what is selected: for a board of keys
    /// on screen and whatever else types without the keyboard.
    pub fn insert(&mut self, text: &str, cx: &mut Context<Self>) {
        if !self.off {
            self.replace(self.selected.clone(), text, cx);
        }
    }

    /// Takes what is selected, or the character before the caret. Says whether there was
    /// anything to take.
    pub fn erase(&mut self, cx: &mut Context<Self>) -> bool {
        if self.off {
            return false;
        }
        let range = if self.selected.is_empty() {
            self.before(self.caret_at())..self.caret_at()
        } else {
            self.selected.clone()
        };
        let any = !range.is_empty();
        if any {
            self.replace(range, "", cx);
        }
        any
    }

    /// Whether a text that is not to be read is shown all the same.
    pub fn revealed(&self) -> bool {
        self.revealed
    }

    pub fn reveal(&mut self, revealed: bool, cx: &mut Context<Self>) {
        self.revealed = revealed;
        cx.notify();
    }

    /// Takes nothing while `off`.
    pub fn turn_off(&mut self, off: bool, cx: &mut Context<Self>) {
        if self.off != off {
            (self.off, self.selecting) = (off, false);
            cx.notify();
        }
    }

    /// Shows the caret though the keys are elsewhere, while `held`.
    pub fn hold_caret(&mut self, held: bool, cx: &mut Context<Self>) {
        if self.held != held {
            self.held = held;
            cx.notify();
        }
    }

    /// Whether what is drawn is dots.
    fn dots(&self) -> bool {
        self.secret && !self.revealed
    }

    /// What is drawn: the text, or a dot for each of its characters.
    fn shown(&self) -> String {
        if self.dots() {
            DOT.repeat(self.text.chars().count())
        } else {
            self.text.clone()
        }
    }

    /// Where a place in the text is in what is drawn.
    fn shown_at(&self, offset: usize) -> usize {
        if self.dots() {
            self.text[..offset].chars().count() * DOT.len()
        } else {
            offset
        }
    }

    /// And where a place in what is drawn is in the text.
    fn offset_at(&self, shown: usize) -> usize {
        if !self.dots() {
            return shown.min(self.text.len());
        }
        let places = self.text.char_indices().map(|(place, _)| place);
        places
            .chain([self.text.len()])
            .nth(shown / DOT.len())
            .unwrap_or(self.text.len())
    }

    fn caret_at(&self) -> usize {
        if self.reversed {
            self.selected.start
        } else {
            self.selected.end
        }
    }

    /// The place one character before `offset`, and the one after.
    fn before(&self, offset: usize) -> usize {
        let places = self.text.grapheme_indices(true).rev();
        places
            .map(|(place, _)| place)
            .find(|place| *place < offset)
            .unwrap_or(0)
    }

    fn after(&self, offset: usize) -> usize {
        let places = self.text.grapheme_indices(true);
        let after = places.map(|(place, _)| place).find(|place| *place > offset);
        after.unwrap_or(self.text.len())
    }

    /// The start of the word before `offset`, and the end of the one after. A text that is
    /// not to be read has no words to stop at: where they are would be read off the caret.
    fn word_before(&self, offset: usize) -> usize {
        if self.dots() {
            return 0;
        }
        let words = self.text.unicode_word_indices().rev();
        words
            .map(|(place, _)| place)
            .find(|place| *place < offset)
            .unwrap_or(0)
    }

    fn word_after(&self, offset: usize) -> usize {
        if self.dots() {
            return self.text.len();
        }
        let words = self.text.unicode_word_indices();
        let ends = words.map(|(place, word)| place + word.len());
        ends.into_iter()
            .find(|end| *end > offset)
            .unwrap_or(self.text.len())
    }

    /// The word, or the stretch between words, that `offset` is in.
    fn word_at(&self, offset: usize) -> Range<usize> {
        if self.dots() {
            return 0..self.text.len();
        }
        let pieces = self.text.split_word_bound_indices();
        let mut pieces = pieces.map(|(place, piece)| place..place + piece.len());
        let around = pieces.find(|piece| piece.contains(&offset) || piece.end == self.text.len());
        around.unwrap_or(offset..offset)
    }

    /// The caret goes to `offset`, and nothing is selected.
    fn move_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        (self.selected, self.reversed, self.told) = (offset..offset, false, false);
        self.wake_caret();
        cx.notify();
    }

    /// The caret goes to `offset`, and what it passes is selected.
    fn select_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        if self.reversed {
            self.selected.start = offset;
        } else {
            self.selected.end = offset;
        }
        if self.selected.end < self.selected.start {
            self.reversed = !self.reversed;
            self.selected = self.selected.end..self.selected.start;
        }
        self.told = false;
        self.wake_caret();
        cx.notify();
    }

    /// Shows the caret, for a whole turn of its blinking from now: it is not to go out
    /// under whoever just moved it or typed.
    fn wake_caret(&mut self) {
        (self.caret, self.blink) = (true, None);
    }

    /// Puts `new` in place of `range`, the caret after it, and tells whoever listens.
    fn replace(&mut self, range: Range<usize>, new: &str, cx: &mut Context<Self>) {
        let new = one_line(new);
        self.text.replace_range(range.clone(), &new);
        let caret = range.start + new.len();
        (self.selected, self.reversed, self.marked) = (caret..caret, false, None);
        self.told = false;
        self.wake_caret();
        cx.emit(Changed);
        cx.notify();
    }

    /// Takes away what is selected, or failing that `otherwise`. Says whether there was
    /// anything.
    fn delete(&mut self, otherwise: Range<usize>, cx: &mut Context<Self>) -> bool {
        let range = if self.selected.is_empty() {
            otherwise
        } else {
            self.selected.clone()
        };
        let any = !range.is_empty() && !self.off;
        if any {
            self.replace(range, "", cx);
        }
        any
    }

    /// What is selected, for the clipboard: nothing of a text that is not to be read.
    fn to_copy(&self) -> Option<String> {
        let copied = !self.selected.is_empty() && !self.dots();
        copied.then(|| self.text[self.selected.clone()].to_owned())
    }

    /// The place in the text nearest to where the pointer is.
    fn place_at(&self, pointer: Point<Pixels>) -> usize {
        let (Some(bounds), Some(line)) = (self.bounds, &self.line) else {
            return self.text.len();
        };
        if self.text.is_empty() {
            return 0;
        }
        let along = pointer.x - bounds.left() + self.scrolled;
        self.offset_at(line.closest_index_for_x(along))
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.off {
            return;
        }
        window.focus(&self.focus, cx);
        window.request_virtual_keyboard();
        let at = self.place_at(event.position);
        match event.click_count {
            // Twice on a word is the word, three times everything.
            2 => {
                let word = self.word_at(at);
                self.move_to(word.start, cx);
                self.select_to(word.end, cx);
            }
            count if count > 2 => {
                self.move_to(0, cx);
                self.select_to(self.text.len(), cx);
            }
            _ if event.modifiers.shift => self.select_to(at, cx),
            _ => {
                self.selecting = true;
                self.move_to(at, cx);
            }
        }
    }

    fn mouse_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        // The release can be lost, as when it happens over another window.
        if self.selecting && !event.dragging() {
            self.selecting = false;
        }
        if self.selecting {
            self.select_to(self.place_at(event.position), cx);
        }
    }

    fn mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.selecting = false;
    }

    /// Starts the caret blinking while the field has the keys, and stops it when not.
    fn blinking(&mut self, focused: bool, cx: &mut Context<Self>) {
        if !focused {
            (self.blink, self.caret) = (None, true);
        } else if self.blink.is_none() {
            self.blink = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(BLINK).await;
                    let blinked = this.update(cx, |this, cx| {
                        this.caret = !this.caret;
                        cx.notify();
                    });
                    if blinked.is_err() {
                        break;
                    }
                }
            }));
        }
    }

    fn utf16_at(&self, offset: usize) -> usize {
        self.text[..offset].encode_utf16().count()
    }

    fn at_utf16(&self, utf16: usize) -> usize {
        let mut counted = 0;
        for (place, character) in self.text.char_indices() {
            if counted >= utf16 {
                return place;
            }
            counted += character.len_utf16();
        }
        self.text.len()
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.utf16_at(range.start)..self.utf16_at(range.end)
    }

    fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.at_utf16(range.start)..self.at_utf16(range.end)
    }
}

/// `text` as a field of one line takes it: breaks and the like are no text for it.
fn one_line(text: &str) -> String {
    let kept = text.chars().filter(|character| !character.is_control());
    kept.collect()
}

impl EntityInputHandler for TextField {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        // What is not to be read is not the system's to read either.
        if self.dots() {
            return None;
        }
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.text[range].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected),
            reversed: self.reversed,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.as_ref().map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        (self.marked, self.told) = (None, false);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.off {
            return;
        }
        let range = range_utf16
            .as_ref()
            .map(|range| self.range_from_utf16(range));
        let range = range
            .or(self.marked.clone())
            .unwrap_or(self.selected.clone());
        self.replace(range, new_text, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.off {
            return;
        }
        let range = range_utf16
            .as_ref()
            .map(|range| self.range_from_utf16(range));
        let range = range
            .or(self.marked.clone())
            .unwrap_or(self.selected.clone());
        let new_text = one_line(new_text);
        self.text.replace_range(range.clone(), &new_text);
        let end = range.start + new_text.len();
        self.marked = (!new_text.is_empty()).then_some(range.start..end);
        // What is selected within what was put in, counted from where that begins.
        let (start_utf16, length_utf16) =
            (self.utf16_at(range.start), new_text.encode_utf16().count());
        self.selected = new_selected_range_utf16.map_or(end..end, |selected| {
            let within = |place: usize| start_utf16 + place.min(length_utf16);
            self.range_from_utf16(&(within(selected.start)..within(selected.end)))
        });
        (self.reversed, self.told) = (false, false);
        self.wake_caret();
        cx.emit(Changed);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let line = self.line.as_ref()?;
        let range = self.range_from_utf16(&range_utf16);
        let along =
            |offset: usize| bounds.left() + line.x_for_index(self.shown_at(offset)) - self.scrolled;
        Some(Bounds::from_corners(
            point(along(range.start), bounds.top()),
            point(along(range.end), bounds.bottom()),
        ))
    }

    fn selection_bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        let bounds = self.bounds_for_range(range_utf16, bounds, window, cx);
        bounds.into_iter().collect()
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        self.bounds?.localize(&point)?;
        Some(self.utf16_at(self.place_at(point)))
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected = self.range_from_utf16(&range_utf16);
        (self.reversed, self.told) = (false, false);
        cx.notify();
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.text.encode_utf16().count())
    }

    fn accepts_text_input(&self, _: &mut Window, _: &mut Context<Self>) -> bool {
        !self.off
    }
}

/// The line of text itself, with what is selected behind it and the caret on it.
struct TextElement {
    input: Entity<TextField>,
}

struct Drawn {
    line: ShapedLine,
    caret: PaintQuad,
    selection: Option<PaintQuad>,
    scrolled: Pixels,
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = Option<Drawn>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let input = self.input.read(cx);
        let style = window.text_style();
        let empty = input.text.is_empty();
        let (shown, colour): (SharedString, _) = if empty {
            (input.like.clone(), rgb(theme::TEXT_QUIET).into())
        } else {
            (input.shown().into(), style.color)
        };
        let run = TextRun {
            len: shown.len(),
            font: style.font(),
            color: colour,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        // What an input method is still putting together is underlined.
        let marked = input.marked.as_ref().filter(|_| !empty);
        let marked = marked.map(|marked| input.shown_at(marked.start)..input.shown_at(marked.end));
        let runs: Vec<TextRun> = match marked {
            Some(marked) => [
                (marked.start, false),
                (marked.len(), true),
                (shown.len() - marked.end, false),
            ]
            .into_iter()
            .filter(|(len, _)| *len > 0)
            .map(|(len, underlined)| TextRun {
                len,
                underline: underlined.then_some(UnderlineStyle {
                    color: Some(colour),
                    thickness: px(1.),
                    wavy: false,
                }),
                ..run.clone()
            })
            .collect(),
            None => vec![run],
        };
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window
            .text_system()
            .shape_line(shown, font_size, &runs, None);
        let along = |offset: usize| {
            if empty {
                px(0.)
            } else {
                line.x_for_index(input.shown_at(offset))
            }
        };
        // As wide as a line of the display is, drawn as big as everything is.
        let caret_width = px(1.5 * crate::size::times(window));
        let caret_at = along(input.caret_at());
        // The text moves under the field for the caret to stay in it, and no further than
        // its own end.
        let room = bounds.size.width - caret_width;
        let most = (line.width - room).max(px(0.));
        let mut scrolled = input.scrolled.min(if empty { px(0.) } else { most });
        if caret_at - scrolled > room {
            scrolled = caret_at - room;
        }
        if caret_at < scrolled {
            scrolled = caret_at;
        }
        let left = bounds.left() - scrolled;
        let selection = (!input.selected.is_empty()).then(|| {
            fill(
                Bounds::from_corners(
                    point(left + along(input.selected.start), bounds.top()),
                    point(left + along(input.selected.end), bounds.bottom()),
                ),
                rgba(theme::SELECTED),
            )
        });
        let caret = fill(
            Bounds::new(
                point(left + caret_at, bounds.top()),
                size(caret_width, bounds.size.height),
            ),
            rgb(theme::VOLT),
        );
        Some(Drawn {
            line,
            caret,
            selection,
            scrolled,
        })
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        drawn: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(drawn) = drawn.take() else {
            return;
        };
        let (focus, off, held, caret_on, selecting, told) = {
            let input = self.input.read(cx);
            (
                input.focus.clone(),
                input.off,
                input.held,
                input.caret,
                !input.selected.is_empty(),
                input.told,
            )
        };
        let focused = focus.is_focused(window) && !off;
        window.handle_input(
            &focus,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        if focused && !told {
            window.notify_text_input_changed(&focus);
        }
        let line_height = window.line_height();
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            if let Some(selection) = drawn.selection.clone() {
                window.paint_quad(selection);
            }
            let origin = point(bounds.left() - drawn.scrolled, bounds.top());
            let painted = drawn
                .line
                .paint(origin, line_height, TextAlign::Left, None, window, cx);
            if let Err(problem) = painted {
                log::warn!("a field's text was not drawn: {problem}");
            }
            // Where the next character goes: not while something is selected, which
            // what is typed takes the place of.
            let shows = if focused { caret_on } else { held && !off };
            if shows && !selecting {
                window.paint_quad(drawn.caret.clone());
            }
        });
        self.input.update(cx, |input, cx| {
            input.line = Some(drawn.line);
            input.bounds = Some(bounds);
            input.scrolled = drawn.scrolled;
            input.told |= focused;
            input.blinking(focused, cx);
        });
    }
}

impl Render for TextField {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .px_3()
            .flex()
            .items_center()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            // The pointer of a place to type, wherever on the field it is.
            .when(!self.off, Styled::cursor_text)
            .on_action(cx.listener(|this, _: &Backspace, _, cx| {
                let before = this.before(this.caret_at())..this.caret_at();
                // With nothing to take, whatever is around the field may have a use for it.
                if !this.delete(before, cx) {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &Delete, _, cx| {
                let after = this.caret_at()..this.after(this.caret_at());
                this.delete(after, cx);
            }))
            .on_action(cx.listener(|this, _: &DeleteWord, _, cx| {
                let word = this.word_before(this.caret_at())..this.caret_at();
                this.delete(word, cx);
            }))
            .on_action(cx.listener(|this, _: &DeleteToStart, _, cx| {
                let all = 0..this.caret_at();
                this.delete(all, cx);
            }))
            .on_action(cx.listener(|this, _: &Left, _, cx| {
                // Out of a selection, to the end of it that the arrow points at.
                let to = if this.selected.is_empty() {
                    this.before(this.caret_at())
                } else {
                    this.selected.start
                };
                this.move_to(to, cx);
            }))
            .on_action(cx.listener(|this, _: &Right, _, cx| {
                let to = if this.selected.is_empty() {
                    this.after(this.caret_at())
                } else {
                    this.selected.end
                };
                this.move_to(to, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectLeft, _, cx| {
                this.select_to(this.before(this.caret_at()), cx);
            }))
            .on_action(cx.listener(|this, _: &SelectRight, _, cx| {
                this.select_to(this.after(this.caret_at()), cx);
            }))
            .on_action(cx.listener(|this, _: &WordLeft, _, cx| {
                this.move_to(this.word_before(this.caret_at()), cx);
            }))
            .on_action(cx.listener(|this, _: &WordRight, _, cx| {
                this.move_to(this.word_after(this.caret_at()), cx);
            }))
            .on_action(cx.listener(|this, _: &SelectWordLeft, _, cx| {
                this.select_to(this.word_before(this.caret_at()), cx);
            }))
            .on_action(cx.listener(|this, _: &SelectWordRight, _, cx| {
                this.select_to(this.word_after(this.caret_at()), cx);
            }))
            .on_action(cx.listener(|this, _: &Home, _, cx| this.move_to(0, cx)))
            .on_action(cx.listener(|this, _: &End, _, cx| this.move_to(this.text.len(), cx)))
            .on_action(cx.listener(|this, _: &SelectHome, _, cx| this.select_to(0, cx)))
            .on_action(cx.listener(|this, _: &SelectEnd, _, cx| {
                this.select_to(this.text.len(), cx);
            }))
            .on_action(cx.listener(|this, _: &SelectAll, _, cx| {
                this.move_to(0, cx);
                this.select_to(this.text.len(), cx);
            }))
            .on_action(cx.listener(|this, _: &Copy, _, cx| {
                if let Some(copied) = this.to_copy() {
                    cx.write_to_clipboard(ClipboardItem::new_string(copied));
                }
            }))
            .on_action(cx.listener(|this, _: &Cut, _, cx| {
                if let Some(cut) = this.to_copy().filter(|_| !this.off) {
                    cx.write_to_clipboard(ClipboardItem::new_string(cut));
                    this.replace(this.selected.clone(), "", cx);
                }
            }))
            .on_action(cx.listener(|this, _: &Paste, _, cx| {
                let pasted = cx.read_from_clipboard().and_then(|item| item.text());
                if let Some(pasted) = pasted {
                    this.insert(&pasted, cx);
                }
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_mouse_move(cx.listener(Self::mouse_move))
            .child(TextElement { input: cx.entity() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Modifiers, TestAppContext, VisualTestContext};

    /// A window that is one field, with the keys.
    fn field(
        make: impl FnOnce(TextField) -> TextField,
        cx: &mut TestAppContext,
    ) -> (Entity<TextField>, &mut VisualTestContext) {
        let (view, cx) = cx.add_window_view(|window, cx| {
            bind_keys(cx);
            let field = make(TextField::new(cx));
            window.focus(&field.focus, cx);
            field
        });
        cx.run_until_parked();
        (view, cx)
    }

    fn state(view: &Entity<TextField>, cx: &mut VisualTestContext) -> (String, Range<usize>) {
        view.read_with(cx, |field, _| (field.text.clone(), field.selected.clone()))
    }

    #[gpui::test]
    fn what_is_typed_goes_where_the_caret_is_and_takes_the_place_of_what_is_selected(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = field(|field| field, cx);
        cx.simulate_input("helo wörld");
        assert_eq!(state(&view, cx), ("helo wörld".to_owned(), 11..11));

        // The caret moves, by characters that are more than a byte too, and to the ends.
        cx.simulate_keystrokes("left left left left");
        assert_eq!(state(&view, cx).1, 6..6);
        cx.simulate_keystrokes("home right right right");
        cx.simulate_input("l");
        assert_eq!(state(&view, cx), ("hello wörld".to_owned(), 4..4));
        cx.simulate_keystrokes("end backspace home delete");
        assert_eq!(state(&view, cx), ("ello wörl".to_owned(), 0..0));

        // A selection grows from the caret, and what is typed takes its place.
        cx.simulate_keystrokes("shift-right shift-right shift-right shift-right");
        assert_eq!(state(&view, cx).1, 0..4);
        cx.simulate_input("a");
        assert_eq!(state(&view, cx), ("a wörl".to_owned(), 1..1));
        // Left out of a selection is its start, and backspace takes all of it.
        cx.simulate_keystrokes("shift-end left shift-end backspace");
        assert_eq!(state(&view, cx), ("a".to_owned(), 1..1));
    }

    #[gpui::test]
    fn words_and_the_clipboard(cx: &mut TestAppContext) {
        let (view, cx) = field(|field| field, cx);
        let word = if cfg!(target_os = "macos") {
            "alt"
        } else {
            "ctrl"
        };
        cx.simulate_input("one two  three");
        cx.simulate_keystrokes(&format!("{word}-left {word}-left"));
        assert_eq!(state(&view, cx).1, 4..4);
        cx.simulate_keystrokes(&format!("{word}-shift-right"));
        assert_eq!(state(&view, cx).1, 4..7);

        // Cut and pasted elsewhere, breaks left out: a field has one line.
        cx.simulate_keystrokes("secondary-x");
        assert_eq!(state(&view, cx).0, "one   three");
        let cut = cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(cut.as_deref(), Some("two"));
        cx.write_to_clipboard(ClipboardItem::new_string("2\n".to_owned()));
        cx.simulate_keystrokes("end secondary-v");
        assert_eq!(state(&view, cx).0, "one   three2");
        // Everything at once, and a word's worth back.
        cx.simulate_keystrokes("secondary-a secondary-c");
        let copied = cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(copied.as_deref(), Some("one   three2"));
        cx.simulate_keystrokes(&format!("end {word}-backspace"));
        assert_eq!(state(&view, cx).0, "one   ");
    }

    #[gpui::test]
    fn the_pointer_puts_the_caret_and_selects(cx: &mut TestAppContext) {
        let (view, cx) = field(|field| field, cx);
        cx.simulate_input("one two three");
        let bounds = view.read_with(cx, |field, _| field.bounds.unwrap());
        let at = |offset: usize, cx: &mut VisualTestContext| {
            let along = view.read_with(cx, |field, _| {
                field.line.as_ref().unwrap().x_for_index(offset)
            });
            point(bounds.left() + along + px(1.), bounds.center().y)
        };

        let (inside, end) = (at(5, cx), at(13, cx));
        cx.simulate_click(inside, Modifiers::none());
        assert_eq!(state(&view, cx).1, 5..5);
        // Held down and moved, it selects; with shift, a click does.
        cx.simulate_mouse_down(inside, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
        assert_eq!(state(&view, cx).1, 5..13);
        let start = at(1, cx);
        cx.simulate_click(start, Modifiers::shift());
        assert_eq!(state(&view, cx).1, 1..5);
        // Twice on a word is the word.
        cx.simulate_event(MouseDownEvent {
            position: inside,
            button: MouseButton::Left,
            click_count: 2,
            ..Default::default()
        });
        assert_eq!(state(&view, cx).1, 4..7);
    }

    #[gpui::test]
    fn what_is_not_to_be_read_is_dots_and_stays_out_of_the_clipboard(cx: &mut TestAppContext) {
        let (view, cx) = field(TextField::secret, cx);
        cx.simulate_input("pass wörd");
        let shown = |cx: &mut VisualTestContext| view.read_with(cx, |field, _| field.shown());
        assert_eq!(shown(cx), DOT.repeat(9));
        // The caret goes by characters all the same, and a word is everything.
        cx.simulate_keystrokes("left left");
        cx.simulate_input("l");
        assert_eq!(state(&view, cx), ("pass wölrd".to_owned(), 9..9));
        cx.write_to_clipboard(ClipboardItem::new_string("before".to_owned()));
        cx.simulate_keystrokes("secondary-a secondary-c secondary-x");
        let held = cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(held.as_deref(), Some("before"));
        assert_eq!(state(&view, cx).0, "pass wölrd");

        // Shown when asked, and then it is text like any.
        view.update(cx, |field, cx| field.reveal(true, cx));
        assert_eq!(shown(cx), "pass wölrd");
        // Off, it takes nothing.
        view.update(cx, |field, cx| field.turn_off(true, cx));
        cx.simulate_input("x");
        cx.simulate_keystrokes("backspace");
        assert_eq!(state(&view, cx).0, "pass wölrd");
    }

    #[gpui::test]
    fn an_input_method_puts_a_character_together_in_place(cx: &mut TestAppContext) {
        let (view, cx) = field(|field| field, cx);
        cx.simulate_input("caf");
        // As the system does it for a dead key: marked first, then replaced by the result.
        view.update_in(cx, |field, window, cx| {
            field.replace_and_mark_text_in_range(None, "´", Some(1..1), window, cx);
        });
        assert_eq!(state(&view, cx), ("caf´".to_owned(), 5..5));
        assert_eq!(
            view.read_with(cx, |field, _| field.marked.clone()),
            Some(3..5)
        );
        view.update_in(cx, |field, window, cx| {
            field.replace_text_in_range(None, "é", window, cx);
        });
        assert_eq!(state(&view, cx), ("café".to_owned(), 5..5));
        assert_eq!(view.read_with(cx, |field, _| field.marked.clone()), None);
    }
}
