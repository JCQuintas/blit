//! Letters for those without a keyboard: a board of keys on screen, gone over with a
//! controller's ways to move and pressed with its buttons (docs/decisions/0035).
//!
//! The view that has the text owns the board and shows it. While it is open that view's key
//! context has no bindings, so every key comes to its key handler as it is and the board is
//! asked first ([`Keyboard::key`]); a real keyboard goes on typing meanwhile.
// ponytail: opened by a controller only, though its keys take a click once it is there. A way
// to open it without one when a touch screen asks for it.

use app::pad::{Button, Kind};
use app::{size::sized, theme};
use gpui::{App, ClickEvent, Div, FontWeight, Window, div, prelude::*, rgb};

/// How many keys a row has.
const ACROSS: usize = 10;
/// The rows of characters, as they are without shift and with the symbols instead.
const LETTERS: [&str; 4] = ["1234567890", "qwertyuiop", "asdfghjkl-", "zxcvbnm./:"];
const SYMBOLS: [&str; 4] = ["!@#$%^&*()", "-_=+[]{}\\|", ";:'\",.<>/?", "`~€£¥§°¿¡·"];
/// The last row: five wide keys, two places each.
const WIDE: [&str; 5] = ["shift", "symbols", "space", "erase", "done"];

/// What a click on a key of the board does, for the view that owns the board to say.
pub(crate) type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// What a key of the board, or a button that stands for one, came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Typed {
    /// The board took the key and nothing is to be done with the text.
    Nothing,
    Text(char),
    Erase,
    /// The board is to be put away.
    Done,
    /// Go on typing in the field after this one, or the one before.
    NextField,
    PreviousField,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Keyboard {
    row: usize,
    /// Of ten, on the last row too, where a key takes two.
    column: usize,
    /// For the next letter only.
    shift: bool,
    symbols: bool,
}

impl Default for Keyboard {
    /// On the "q".
    fn default() -> Self {
        Self {
            row: 1,
            column: 0,
            shift: false,
            symbols: false,
        }
    }
}

impl Keyboard {
    fn rows(&self) -> [&'static str; 4] {
        if self.symbols { SYMBOLS } else { LETTERS }
    }

    /// The character the key at a place types as things are.
    fn character(&self, row: usize, column: usize) -> Option<char> {
        let character = self.rows().get(row)?.chars().nth(column)?;
        Some(if self.shift {
            character.to_ascii_uppercase()
        } else {
            character
        })
    }

    /// Takes a key, by its name: a way to move goes over the board, a controller's button
    /// does what the line under the board says. `None` for a key that is not the board's,
    /// which is whatever a real keyboard types.
    pub(crate) fn key(&mut self, key: &str) -> Option<Typed> {
        let last = LETTERS.len();
        match key {
            "up" => self.row = self.row.saturating_sub(1),
            "down" => self.row = (self.row + 1).min(last),
            // A step is a whole key: two places on the last row.
            "left" if self.row == last => self.column = (self.column / 2).saturating_sub(1) * 2,
            "right" if self.row == last => self.column = (self.column / 2 + 1).min(4) * 2,
            "left" => self.column = self.column.saturating_sub(1),
            "right" => self.column = (self.column + 1).min(ACROSS - 1),
            "padaccept" => return Some(self.press()),
            "padwest" => return Some(Typed::Erase),
            "padnorth" => return Some(Typed::Text(' ')),
            "padlb" => self.shift = !self.shift,
            "padrb" => self.symbols = !self.symbols,
            "padlt" => return Some(Typed::PreviousField),
            "padrt" => return Some(Typed::NextField),
            "padstart" | "padback" | "escape" | "enter" => return Some(Typed::Done),
            // No use here, and not to be taken for typing.
            "padselect" | "padls" | "padrs" => {}
            _ => return None,
        }
        Some(Typed::Nothing)
    }

    /// A click on the key at a place, as `render` numbers them: the board goes there and the
    /// key is pressed.
    pub(crate) fn click(&mut self, row: usize, column: usize) -> Typed {
        (self.row, self.column) = (row.min(LETTERS.len()), column.min(ACROSS - 1));
        self.press()
    }

    /// Presses the key the board is on.
    fn press(&mut self) -> Typed {
        if let Some(character) = self.character(self.row, self.column) {
            self.shift = false;
            return Typed::Text(character);
        }
        match WIDE[(self.column / 2).min(4)] {
            "shift" => self.shift = !self.shift,
            "symbols" => self.symbols = !self.symbols,
            "space" => return Typed::Text(' '),
            "erase" => return Typed::Erase,
            _ => return Typed::Done,
        }
        Typed::Nothing
    }

    /// The board, to lay along the bottom of a view. `fields` is whether there are other
    /// fields to go on to; `kind` whose words to name the buttons in; `click` what a click
    /// on the key at a row and a column does, which is to hand them to [`Keyboard::click`].
    pub(crate) fn render(
        &self,
        kind: Kind,
        fields: bool,
        click: impl Fn(usize, usize) -> Click,
    ) -> Div {
        let key = |label: String, on: bool, wide: bool, row: usize, column: usize| {
            div()
                .id(("key", row * ACROSS + column))
                .cursor_pointer()
                .on_click(click(row, column))
                .h(sized(40.))
                // Narrower where the window is: the board is all in view.
                .w(sized(if wide { 100. } else { 48. }))
                .min_w_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(sized(8.))
                // The key the board is on is white, as the one button of a screen is: to
                // find from across a room.
                .map(|key| {
                    if on {
                        key.bg(rgb(theme::WHITE))
                            .text_color(rgb(theme::INK))
                            .font_weight(FontWeight::BOLD)
                    } else {
                        key.bg(rgb(theme::RAISED))
                            .hover(|style| style.bg(rgb(theme::LIT)))
                            .active(|style| style.bg(rgb(theme::PRESSED)))
                    }
                })
                .child(label)
        };
        let row = || div().max_w_full().px(sized(4.)).flex().gap(sized(4.));
        let characters = (0..LETTERS.len()).map(|at| {
            row().children((0..ACROSS).filter_map(|column| {
                let character = self.character(at, column)?;
                let on = (self.row, self.column) == (at, column);
                Some(key(character.to_string(), on, false, at, column))
            }))
        });
        let wide = row().children(WIDE.iter().enumerate().map(|(at, name)| {
            let label = match *name {
                "shift" if self.shift => "SHIFT",
                "symbols" if self.symbols => "letters",
                name => name,
            };
            let on = self.row == LETTERS.len() && self.column / 2 == at;
            key(label.to_owned(), on, true, LETTERS.len(), at * 2)
        }));
        let says = |button: Button, what: &'static str| (kind.label(button).to_owned(), what);
        let mut legend = vec![
            says(Button::Accept, "type"),
            says(Button::West, "erase"),
            says(Button::North, "space"),
            says(Button::LeftBumper, "shift"),
            says(Button::RightBumper, "symbols"),
        ];
        if fields {
            let both = format!(
                "{} {}",
                kind.label(Button::LeftTrigger),
                kind.label(Button::RightTrigger)
            );
            legend.push((both, "field"));
        }
        legend.push(says(Button::Start, "done"));
        div()
            .debug_selector(|| "keyboard".to_owned())
            .flex_none()
            .w_full()
            .py(sized(12.))
            .flex()
            .flex_col()
            .items_center()
            .gap(sized(4.))
            .bg(rgb(theme::SHELF))
            .border_t_1()
            .border_color(rgb(theme::LINE))
            .children(characters)
            .child(wide)
            // As the line along the bottom of other screens says it: a controller's
            // buttons, round.
            .child(
                div()
                    .pt(sized(8.))
                    .max_w_full()
                    .px(sized(8.))
                    .flex()
                    .flex_wrap()
                    .justify_center()
                    .items_center()
                    .gap_x(sized(18.))
                    .gap_y(sized(6.))
                    .text_size(sized(13.))
                    .children(legend.into_iter().map(|(press, what)| {
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(sized(6.))
                            .child(app::legend::button(press))
                            .child(div().text_color(rgb(theme::TEXT_SOFT)).child(what))
                    })),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pressed(board: &mut Keyboard, keys: &str) -> Vec<Typed> {
        keys.split_whitespace()
            .map(|key| board.key(key).unwrap())
            .filter(|typed| *typed != Typed::Nothing)
            .collect()
    }

    #[test]
    fn the_board_is_gone_over_and_types_what_it_is_on() {
        let mut board = Keyboard::default();
        // From "q": itself, the "w" beside it, the "s" under that.
        let typed = pressed(&mut board, "padaccept right padaccept down padaccept");
        assert_eq!(
            typed,
            [Typed::Text('q'), Typed::Text('w'), Typed::Text('s')]
        );
        // Not past the edges.
        let typed = pressed(&mut board, "left left left up up up padaccept");
        assert_eq!(typed, [Typed::Text('1')]);
        let typed = pressed(
            &mut board,
            "right right right right right right right right right right right padaccept",
        );
        assert_eq!(typed, [Typed::Text('0')]);
    }

    #[test]
    fn shift_is_for_one_letter_and_symbols_stay() {
        let mut board = Keyboard::default();
        let typed = pressed(&mut board, "padlb padaccept padaccept");
        assert_eq!(typed, [Typed::Text('Q'), Typed::Text('q')]);
        let typed = pressed(&mut board, "padrb padaccept padaccept padrb padaccept");
        assert_eq!(
            typed,
            [Typed::Text('-'), Typed::Text('-'), Typed::Text('q')]
        );
        // Every sign a password is likely made of is on one page or the other.
        for sign in "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~".chars() {
            let has = |rows: [&str; 4]| rows.iter().any(|row| row.contains(sign));
            assert!(has(LETTERS) || has(SYMBOLS), "{sign}");
        }
        for row in LETTERS.iter().chain(&SYMBOLS) {
            assert_eq!(row.chars().count(), ACROSS);
        }
    }

    #[test]
    fn the_last_row_has_wide_keys_and_the_buttons_have_shortcuts() {
        let mut board = Keyboard::default();
        // Down from "q" to the last row: under it is shift, two places wide.
        let typed = pressed(&mut board, "down down down padaccept up up up padaccept");
        assert_eq!(typed, [Typed::Text('Q')]);
        // Along the last row a step is a key: symbols, space, erase, done, and no further.
        let typed = pressed(
            &mut board,
            "down down down right right padaccept right padaccept right padaccept right padaccept",
        );
        assert_eq!(
            typed,
            [Typed::Text(' '), Typed::Erase, Typed::Done, Typed::Done]
        );
        // Up from "done" is the key over its left half.
        assert_eq!(pressed(&mut board, "up padaccept"), [Typed::Text('/')]);
        let typed = pressed(&mut board, "padwest padnorth padlt padrt padstart padback");
        assert_eq!(
            typed,
            [
                Typed::Erase,
                Typed::Text(' '),
                Typed::PreviousField,
                Typed::NextField,
                Typed::Done,
                Typed::Done
            ]
        );
        // What a real keyboard types is not the board's.
        assert_eq!(board.key("a"), None);
        assert_eq!(board.key("backspace"), None);
        // A click presses the key it is on, and the board is there afterwards.
        assert_eq!(board.click(2, 1), Typed::Text('s'));
        assert_eq!(board.click(LETTERS.len(), 6), Typed::Erase);
        assert_eq!(pressed(&mut board, "left padaccept"), [Typed::Text(' ')]);
    }
}
