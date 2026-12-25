//! The colours both programs draw with, each named for what it is for and written once.
//! `rgb` takes the ones of six digits, `rgba` the ones of eight. `design/` shows them all,
//! on its sheet of what the brand is (docs/decisions/0068).

/// What everything stands on. A screen with artwork in front takes a tint of it over this.
pub const GROUND: u32 = 0x0b0b0d;
/// A band across the window that something stands on: the side of a form, the board of keys.
pub const SHELF: u32 = 0x121215;
/// A panel: a menu, a list to pick from, a dialog.
pub const SURFACE: u32 = 0x18191d;
/// Where a picture is to come; what is typed into; a button that only stands by.
pub const RAISED: u32 = 0x23242a;
/// The same under the pointer.
pub const LIT: u32 = 0x2e3038;
/// And while the pointer's button is held down on it.
pub const PRESSED: u32 = 0x3a3c45;
/// A line between things, and around a panel.
pub const LINE: u32 = 0x26272c;
/// A line that is all there is to find something by: the edge of what is typed into, of a
/// key's cap. Four to one against the ground.
pub const LINE_STRONG: u32 = 0x74767c;

/// What is read.
pub const TEXT: u32 = 0xf4f5f6;
/// What is read beside it: a description, a name the selection is not on.
pub const TEXT_SOFT: u32 = 0xc9ccd1;
/// What is said beside that: a label, a count, a hint. Seven to one against the ground.
pub const TEXT_QUIET: u32 = 0x9a9ea6;

/// The programs' own colour: the mark, how far something was played, what is on, what is
/// new. Never where the selection is: that is white.
pub const VOLT: u32 = 0xc6ff3a;
/// Behind something that is on and says so in the colour: a filter that narrows.
pub const VOLT_WASH: u32 = 0xc6ff_3a24;
/// What stands on white or on the programs' colour.
pub const INK: u32 = 0x0b0b0d;
/// Where the selection is, the one button that goes on, and the knob of a bar.
pub const WHITE: u32 = 0xffffff;
/// That button under the pointer, and held.
pub const WHITE_OVER: u32 = 0xe4e5e7;
pub const WHITE_PRESSED: u32 = 0xcbccd0;
/// Behind what is selected of a text in a field.
pub const SELECTED: u32 = 0xc6ff_3a59;

/// The columns of the programs' marks, the first to the last.
pub const MARK: [u32; 5] = [0xd6ff62, 0xc6ff3a, 0xb3ec2a, 0x9ed61f, 0x88c014];

/// Something went wrong; and what takes something away.
pub const WRONG: u32 = 0xff5a52;
/// A button of that colour under the pointer, and held.
pub const WRONG_OVER: u32 = 0xe8514a;
pub const WRONG_PRESSED: u32 = 0xcf4842;
/// A favourite's heart.
pub const HEART: u32 = 0xff4d6d;

/// A panel over the picture that has to be read: a list beside it.
pub const OVER: u32 = 0x1212_15f7;
/// One that only says something: a title, a message.
pub const OVER_THIN: u32 = 0x1212_15d9;
/// What darkens a picture behind what is read on it, at its darkest; it fades to
/// [`SCRIM_END`].
pub const SCRIM: u32 = 0x0b0b_0df0;
pub const SCRIM_END: u32 = 0x0b0b_0d00;
/// The same for the player, over what plays.
pub const SCRIM_PLAYER: u32 = 0x0000_00e0;
pub const SCRIM_PLAYER_END: u32 = 0x0000_0000;
/// What dims a screen behind a dialog.
pub const VEIL: u32 = 0x0000_009e;
/// A button on a picture, the same under the pointer, and held.
pub const ON_PICTURE: u32 = 0xffff_ff29;
pub const ON_PICTURE_HOVER: u32 = 0xffff_ff42;
pub const ON_PICTURE_PRESSED: u32 = 0xffff_ff57;
/// The row of a list that the selection or the pointer is on, and the same held.
pub const ROW_LIT: u32 = 0xffff_ff1a;
pub const ROW_PRESSED: u32 = 0xffff_ff2b;
/// The bar that says how far a list goes, three to one against the ground, and the same
/// under the pointer or held.
pub const BAR: u32 = 0xffff_ff59;
pub const BAR_LIT: u32 = 0xffff_ff8c;
/// The part of a bar not yet played, and what is loaded of it.
pub const TRACK: u32 = 0xffff_ff4d;
pub const TRACK_LOADED: u32 = 0xffff_ff66;
/// Behind a mark on a card's picture, to tell it from the picture.
pub const SHADE: u32 = 0x0000_0099;
/// What a panel casts on what is behind it.
pub const SHADOW: u32 = 0x0000_008c;

/// What everything is written in (docs/decisions/0068): Archivo, whose files the programs
/// bring with them (`fonts/`), so that a name looks the same on every system.
pub const FONT: &str = "Archivo";
/// Its narrow, heavy cut (ExtraCondensed, ExtraBold): names in capitals, as a poster sets
/// them. Under a family name of its own, which `fonts/name_cuts.py` gives the file: by
/// the name it comes with, Windows files it under "Archivo" and does not find it.
pub const FONT_NARROW: &str = "Archivo Titles";
/// Its wide, heavy cut (SemiExpanded, ExtraBold): the programs' own names. Named likewise.
pub const FONT_WIDE: &str = "Archivo Wordmark";

/// `ground` with a little of `colour` in it, red, green and blue: what is under a picture
/// that goes across the window takes after it, so that one film's page is not another's
/// (docs/decisions/0068).
pub fn tinted(ground: u32, colour: [u8; 3]) -> u32 {
    let mix = |shift: u32, colour: u8| {
        let ground = (ground >> shift) & 0xff;
        (ground * 86 + u32::from(colour) * 14) / 100
    };
    mix(16, colour[0]) << 16 | mix(8, colour[1]) << 8 | mix(0, colour[2])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tint_is_mostly_the_ground() {
        assert_eq!(tinted(GROUND, [0x0b, 0x0b, 0x0d]), GROUND);
        // A seventh of the way to white, each part by itself.
        assert_eq!(tinted(0x00_00_00, [255, 0, 100]), 0x23_00_0e);
    }

    /// What a font's file says its family is, whether it names another one for systems
    /// that know more than four faces to a family, and how wide it says it is.
    fn said(font: &[u8]) -> (String, bool, usize) {
        let two = |at: usize| usize::from(u16::from_be_bytes([font[at], font[at + 1]]));
        let table = |tag: &[u8]| {
            let at = (0..two(4))
                .map(|index| 12 + 16 * index)
                .find(|&at| &font[at..at + 4] == tag)
                .expect("the table");
            two(at + 8) << 16 | two(at + 10)
        };
        let names = table(b"name");
        let strings = names + two(names + 4);
        let (mut family, mut another) = (String::new(), false);
        for record in (0..two(names + 2)).map(|index| names + 6 + 12 * index) {
            let text = strings + two(record + 10);
            match two(record + 6) {
                1 => {
                    let units: Vec<u16> = font[text..text + two(record + 8)]
                        .chunks(2)
                        .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
                        .collect();
                    family = String::from_utf16_lossy(&units);
                }
                16 => another = true,
                _ => {}
            }
        }
        (family, another, two(table(b"OS/2") + 6))
    }

    #[test]
    fn each_cut_is_a_family_of_its_own_by_the_name_asked_for() {
        // Windows reads a width out of a family's name, and GPUI asks for a family at its
        // usual width only (`fonts/name_cuts.py`): Archivo's files as they come fail here.
        let narrow = include_bytes!("../fonts/ArchivoExtraCondensed-ExtraBold.ttf");
        let wide = include_bytes!("../fonts/ArchivoSemiExpanded-ExtraBold.ttf");
        assert_eq!(said(narrow), (FONT_NARROW.to_owned(), false, 5));
        assert_eq!(said(wide), (FONT_WIDE.to_owned(), false, 5));
    }
}
