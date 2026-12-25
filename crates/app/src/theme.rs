//! The colours both programs draw with, each named for what it is for and written once.
//! `rgb` takes the ones of six digits, `rgba` the ones of eight.

/// What everything stands on.
pub const GROUND: u32 = 0x0b0f19;
/// A band across the window that something stands on, such as the board of keys.
pub const SHELF: u32 = 0x0f172a;
/// What is typed into, and a list to pick from.
pub const SURFACE: u32 = 0x111827;
/// Under the pointer; and where a picture is to come.
pub const RAISED: u32 = 0x1f2937;
/// A line around something; and a button that cannot be pressed now.
pub const LINE: u32 = 0x374151;
/// Under the pointer while its button is held down: a step on from under the pointer.
pub const PRESSED: u32 = 0x4b5563;
/// A line that is all there is to find something by: the edge of what is typed into, of a
/// key's cap. Four to one against the ground, where the other is under two.
pub const LINE_STRONG: u32 = 0x6b7280;

/// What is read.
pub const TEXT: u32 = 0xf9fafb;
/// A name under a picture that the selection is not on.
pub const TEXT_SOFT: u32 = 0xd1d5db;
/// What is said beside it: a label, a count, a hint. Seven to one against the ground.
pub const TEXT_QUIET: u32 = 0x9ca3af;

/// Where the selection is, what can be followed, and how far something was played.
pub const ACCENT: u32 = 0x60a5fa;
/// A button that goes on, and a mark on a picture. White on it is five to one.
pub const ACCENT_FILL: u32 = 0x2563eb;
/// The same under the pointer.
pub const ACCENT_FILL_OVER: u32 = 0x1d4ed8;
/// The same held back: a key that is on, a button that enter would not press.
pub const ACCENT_DIM: u32 = 0x1e3a8a;
/// Behind what is selected of a text in a field. The text on it is seven to one.
pub const SELECTED: u32 = 0x2563_eb99;
/// What stands on a fill, and the seek bar.
pub const WHITE: u32 = 0xffffff;

/// The columns of Blit's own mark, the first to the last, as its icon has them
/// (`tools/package/icons/blit.svg`).
pub const MARK: [u32; 5] = [0x60a5fa, 0x4f96f6, 0x3f86f1, 0x3074ee, 0x2563eb];

/// Something went wrong.
pub const WRONG: u32 = 0xfca5a5;
/// A favourite's heart.
pub const HEART: u32 = 0xf87171;

/// A panel over the picture that has to be read: the controls, a list.
pub const OVER: u32 = 0x1118_27f2;
/// One that only says something: a title, a message.
pub const OVER_THIN: u32 = 0x1118_27d9;
/// The edge of a key's cap on a button filled with the accent.
pub const ON_FILL_LINE: u32 = 0xffff_ff99;
/// A button on the picture, and the same under the pointer.
pub const ON_PICTURE: u32 = 0xffff_ff1a;
pub const ON_PICTURE_HOVER: u32 = 0xffff_ff33;
/// And while the pointer's button is held down on it.
pub const ON_PICTURE_PRESSED: u32 = 0xffff_ff4d;
/// The row of a list over the picture that the selection or the pointer is on.
pub const ROW_LIT: u32 = 0xffff_ff26;
/// And while the pointer's button is held down on it.
pub const ROW_PRESSED: u32 = 0xffff_ff40;
/// The bar that says how far a list goes, three to one against the ground, and the same
/// under the pointer or held.
pub const BAR: u32 = 0xffff_ff59;
pub const BAR_LIT: u32 = 0xffff_ff8c;
/// The part of the seek bar not yet played: three to one against the bar it is on.
pub const TRACK: u32 = 0xffff_ff66;
/// Behind a mark on a card's picture, to tell it from the picture.
pub const SHADE: u32 = 0x0000_0099;
