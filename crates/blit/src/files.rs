//! The list Blit shows while it has nothing to play: the folders of one folder and the files
//! in it that can be played, to pick from with the keys, the pointer or a controller.

use app::{Icon, legend, pad, size::sized, theme};
use gpui::{
    App, Context, Div, EventEmitter, FocusHandle, KeyBinding, ScrollStrategy, Stateful, Task,
    UniformListScrollHandle, Window, actions, div, prelude::*, rgb, uniform_list,
};
use std::{
    ops::Range,
    path::{Path, PathBuf},
};

actions!(
    blit_files,
    [
        MoveUp, MoveDown, Open, Parent, First, Last, PageUp, PageDown
    ]
);

/// The key context of the list.
const CONTEXT: &str = "Files";
/// How high a row is, and how many a page up or down moves by.
const ROW: f32 = 32.;
const PAGE: usize = 10;

pub(crate) fn bind_keys(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("up", MoveUp, context),
        KeyBinding::new("down", MoveDown, context),
        KeyBinding::new("enter", Open, context),
        KeyBinding::new("right", Open, context),
        KeyBinding::new("backspace", Parent, context),
        KeyBinding::new("left", Parent, context),
        KeyBinding::new("escape", Parent, context),
        KeyBinding::new("home", First, context),
        KeyBinding::new("end", Last, context),
        KeyBinding::new("pageup", PageUp, context),
        KeyBinding::new("pagedown", PageDown, context),
        KeyBinding::new(legend::KEY, legend::ShowKeys, context),
        // A controller's buttons (`app::pad`); its ways to move are the arrow keys.
        KeyBinding::new("padaccept", Open, context),
        KeyBinding::new("padback", Parent, context),
        KeyBinding::new("padlb", PageUp, context),
        KeyBinding::new("padrb", PageDown, context),
        KeyBinding::new("padlt", First, context),
        KeyBinding::new("padrt", Last, context),
    ]);
}

/// Somebody picked this file to play.
pub(crate) struct Picked(pub PathBuf);

/// What a file's name ends in when it is something to play.
const PLAYABLE: &[&str] = &[
    "3gp", "aac", "avi", "flac", "flv", "m2ts", "m4a", "m4v", "mka", "mkv", "mov", "mp3", "mp4",
    "mpeg", "mpg", "mts", "oga", "ogg", "ogv", "opus", "ts", "wav", "webm", "wma", "wmv",
];

fn playable(path: &Path) -> bool {
    path.extension()
        .and_then(|ending| ending.to_str())
        .is_some_and(|ending| PLAYABLE.contains(&ending.to_ascii_lowercase().as_str()))
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    name: String,
    path: PathBuf,
    folder: bool,
}

/// What is above the top of a disk, on a system that has a top for each: the disks. No
/// path is written so.
fn disks() -> PathBuf {
    PathBuf::new()
}

/// What a folder is shown as having: its folders first, then what can be played, each kind
/// by name. Nothing whose name begins with a dot. Reads the disk.
/// Why a folder could not be listed, in words for whoever picked it, and after them the
/// system's own for what the words do not cover.
fn plainly(problem: &std::io::Error) -> String {
    use std::io::ErrorKind as Kind;
    match problem.kind() {
        Kind::PermissionDenied => "This folder may not be opened.".to_owned(),
        Kind::NotFound => "This folder is not there.".to_owned(),
        _ => format!("This folder cannot be read: {problem}"),
    }
}

fn listing(dir: &Path) -> std::io::Result<Vec<Entry>> {
    if dir == disks() {
        let tops = platform::disks::tops().into_iter().map(|path| Entry {
            // `C:`, without the stroke that a folder is shown with anyway.
            name: path.display().to_string().trim_end_matches('\\').to_owned(),
            path,
            folder: true,
        });
        return Ok(tops.collect());
    }
    let mut entries: Vec<Entry> = std::fs::read_dir(dir)?
        // One entry that cannot be read does not hide the others.
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            // A link to a folder is a folder.
            let folder = path.is_dir();
            (!name.starts_with('.') && (folder || playable(&path))).then_some(Entry {
                name,
                path,
                folder,
            })
        })
        .collect();
    entries.sort_by_cached_key(|entry| (!entry.folder, entry.name.to_lowercase()));
    Ok(entries)
}

pub(crate) struct Files {
    dir: PathBuf,
    entries: Vec<Entry>,
    /// The folder has been read, or could not be.
    read: bool,
    problem: Option<String>,
    /// The entry the keys are on.
    selected: usize,
    scroll: UniformListScrollHandle,
    /// Replaced when another folder is gone to.
    reading: Task<()>,
    focus: FocusHandle,
}

impl EventEmitter<Picked> for Files {}

impl Files {
    /// The list of `dir`, on the entry `on` if it has it.
    pub(crate) fn new(dir: PathBuf, on: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            dir: PathBuf::new(),
            entries: Vec::new(),
            read: false,
            problem: None,
            selected: 0,
            scroll: UniformListScrollHandle::default(),
            reading: Task::ready(()),
            focus: cx.focus_handle(),
        };
        this.go(dir, on, cx);
        this
    }

    pub(crate) fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// Shows `dir`, on the entry `on` if it has it. The disk is read out of the way.
    fn go(&mut self, dir: PathBuf, on: Option<PathBuf>, cx: &mut Context<Self>) {
        let from = dir.clone();
        let listed = cx
            .background_executor()
            .spawn(async move { listing(&from) });
        self.dir = dir;
        (self.entries, self.read, self.problem, self.selected) = (Vec::new(), false, None, 0);
        self.reading = cx.spawn(async move |this, cx| {
            let listed = listed.await;
            this.update(cx, |this, cx| {
                this.read = true;
                match listed {
                    Ok(entries) => {
                        let at = |on: PathBuf| entries.iter().position(|entry| entry.path == on);
                        this.selected = on.and_then(at).unwrap_or(0);
                        this.entries = entries;
                        this.scroll
                            .scroll_to_item(this.selected, ScrollStrategy::Center);
                    }
                    Err(problem) => this.problem = Some(plainly(&problem)),
                }
                cx.notify();
            })
            .ok();
        });
        cx.notify();
    }

    /// Puts the keys on the entry at `to`, or on the last one if there are fewer.
    fn move_to(&mut self, to: usize, cx: &mut Context<Self>) {
        self.selected = to.min(self.entries.len().saturating_sub(1));
        self.scroll
            .scroll_to_item(self.selected, ScrollStrategy::Nearest);
        cx.notify();
    }

    /// Goes into the folder the keys are on, or has the file there played.
    fn open(&mut self, cx: &mut Context<Self>) {
        let Some(entry) = self.entries.get(self.selected).cloned() else {
            return;
        };
        if entry.folder {
            self.go(entry.path, None, cx);
        } else {
            cx.emit(Picked(entry.path));
        }
    }

    /// Goes to the folder this one is in, on this one there. Above the top of a disk are
    /// the disks, on Windows, and nothing elsewhere.
    fn parent(&mut self, cx: &mut Context<Self>) {
        let above = match self.dir.parent() {
            Some(parent) => parent.to_owned(),
            None if cfg!(target_os = "windows") && self.dir != disks() => disks(),
            None => return,
        };
        self.go(above, Some(self.dir.clone()), cx);
    }

    /// For the output of a scripted check: where the list is and what the keys are on.
    pub(crate) fn summary(&self) -> String {
        let selected = self.entries.get(self.selected).map(|entry| &entry.name);
        format!(
            "at={:?} items={} selected={selected:?} problem={:?}",
            self.dir,
            self.entries.len(),
            self.problem
        )
    }

    /// Whether there is something to pick.
    pub(crate) fn has_entries(&self) -> bool {
        self.problem.is_none() && !self.entries.is_empty()
    }

    fn rows(&self, rows: Range<usize>, cx: &mut Context<Self>) -> Vec<Stateful<Div>> {
        rows.filter_map(|index| {
            let entry = self.entries.get(index)?;
            let on = index == self.selected;
            // A folder by its sign, not by a colour that elsewhere says where the keys are.
            let sign = if entry.folder {
                Icon::Folder
            } else {
                Icon::Play
            };
            let name = entry.name.clone();
            let row = div()
                .id(("file", index))
                .h(sized(ROW))
                .w_full()
                // With the ring, as far in as the arrow up and the line of keys.
                .px(sized(7.))
                .flex()
                .items_center()
                .gap_2()
                .rounded_md()
                .text_sm()
                .text_color(rgb(theme::TEXT))
                .cursor_pointer()
                // The row the keys are on has a ring; the pointer's only the shade.
                .border_1()
                .border_color(if on {
                    rgb(theme::ACCENT).into()
                } else {
                    gpui::transparent_black()
                })
                .when(on, |row| row.bg(rgb(theme::RAISED)))
                .hover(|style| style.bg(rgb(theme::RAISED)))
                .active(|style| style.bg(rgb(theme::PRESSED)))
                .child(
                    sign.element()
                        .flex_none()
                        .size_4()
                        .text_color(rgb(theme::TEXT_QUIET)),
                )
                .child(div().min_w_0().truncate().child(name))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.selected = index;
                    this.open(cx);
                }));
            Some(row)
        })
        .collect()
    }
}

impl Render for Files {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let words = |words: String, colour: u32| {
            div()
                // As far in as a list's rows.
                .px_4()
                .py_3()
                .text_sm()
                .text_color(rgb(colour))
                .child(words)
                .into_any_element()
        };
        let count = self.entries.len();
        let body = match (&self.problem, self.read, count) {
            (Some(problem), ..) => words(problem.clone(), theme::WRONG),
            // Soon over, and said in no words: they would only flash.
            (None, false, _) => div().into_any_element(),
            (None, true, 0) => words(
                "nothing to play in this folder".to_owned(),
                theme::TEXT_QUIET,
            ),
            _ => {
                let list = uniform_list(
                    "files",
                    count,
                    cx.processor(|this, rows: Range<usize>, _, cx| this.rows(rows, cx)),
                )
                .track_scroll(&self.scroll)
                .flex_1()
                // The rows end where the bar begins.
                .pl_2()
                .pr(sized(app::scrollbar::WIDTH));
                let scroll = self.scroll.0.borrow().base_handle.clone();
                app::scrollbar::beside(list, "files-bar", &scroll)
                    .size_full()
                    .into_any_element()
            }
        };
        // What the buttons of the controller last used do, or else the keys.
        let says = [
            (pad::Button::Accept, "open"),
            (pad::Button::Back, "up a folder"),
        ];
        let keys = [("enter", "open"), ("backspace", "up a folder")];
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(theme::GROUND))
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &MoveUp, _, cx| {
                this.move_to(this.selected.saturating_sub(1), cx);
            }))
            .on_action(cx.listener(|this, _: &MoveDown, _, cx| {
                this.move_to(this.selected + 1, cx);
            }))
            .on_action(cx.listener(|this, _: &PageUp, _, cx| {
                this.move_to(this.selected.saturating_sub(PAGE), cx);
            }))
            .on_action(cx.listener(|this, _: &PageDown, _, cx| {
                this.move_to(this.selected + PAGE, cx);
            }))
            .on_action(cx.listener(|this, _: &First, _, cx| this.move_to(0, cx)))
            .on_action(cx.listener(|this, _: &Last, _, cx| this.move_to(usize::MAX, cx)))
            .on_action(cx.listener(|this, _: &Open, _, cx| this.open(cx)))
            .on_action(cx.listener(|_, _: &legend::ShowKeys, _, cx| {
                legend::toggle_keys(cx);
            }))
            .on_action(cx.listener(|this, _: &Parent, _, cx| this.parent(cx)))
            // A pointer's button for going back is the key for it.
            .on_mouse_down(
                gpui::MouseButton::Navigate(gpui::NavigationDirection::Back),
                cx.listener(|this, _, _, cx| this.parent(cx)),
            )
            .child(
                div()
                    .flex_none()
                    .px_3()
                    .pt_3()
                    .pb_2()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_color(rgb(theme::TEXT))
                    // The way up a folder, for a pointer, which has no key for it.
                    .child(
                        div()
                            .id("up")
                            .debug_selector(|| "up".to_owned())
                            .flex_none()
                            .p_1()
                            .rounded_md()
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(theme::RAISED)))
                            .active(|style| style.bg(rgb(theme::PRESSED)))
                            .child(Icon::Up.element().size_5().text_color(rgb(theme::TEXT)))
                            .on_click(cx.listener(|this, _, _, cx| this.parent(cx))),
                    )
                    // Its own name first, whole: a long way to it is cut at its far end.
                    .child(
                        div()
                            .flex_none()
                            .debug_selector(|| "folder".to_owned())
                            .child(match self.dir.file_name() {
                                Some(name) => name.to_string_lossy().into_owned(),
                                None if self.dir == disks() => "Drives".to_owned(),
                                None => self.dir.display().to_string(),
                            }),
                    )
                    .children(self.dir.parent().map(|parent| {
                        div()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .text_color(rgb(theme::TEXT_QUIET))
                            .child(format!("in {}", parent.display()))
                    })),
            )
            .child(div().flex_1().min_h_0().child(body))
            // For somebody at a controller, or when the keys are asked for.
            .children(legend::line(&says, &keys, cx).map(|line| {
                div()
                    .flex_none()
                    .h(sized(32.))
                    .px_4()
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    .debug_selector(|| "legend".to_owned())
                    .child(line)
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_shows_its_folders_and_what_can_be_played_by_name() {
        let dir = std::env::temp_dir().join(format!("blit-files-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Shows")).unwrap();
        std::fs::create_dir_all(dir.join(".hidden")).unwrap();
        for name in [
            "b film.MKV",
            "A film.mp4",
            "notes.txt",
            ".a film.mp4",
            "song.flac",
        ] {
            std::fs::write(dir.join(name), b"").unwrap();
        }
        let names: Vec<(String, bool)> = listing(&dir)
            .unwrap()
            .into_iter()
            .map(|entry| (entry.name, entry.folder))
            .collect();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            names,
            [
                ("Shows".to_owned(), true),
                ("A film.mp4".to_owned(), false),
                ("b film.MKV".to_owned(), false),
                ("song.flac".to_owned(), false),
            ]
        );
        // A folder that is not there is a problem to say, not an empty one, and in words.
        let problem = listing(&dir).unwrap_err();
        assert_eq!(plainly(&problem), "This folder is not there.");
    }

    #[test]
    fn above_a_disk_are_the_disks_where_there_are_several() {
        let above: Vec<Entry> = listing(&disks()).unwrap();
        if cfg!(target_os = "windows") {
            let here = std::env::temp_dir();
            let mine = above.iter().find(|disk| here.starts_with(&disk.path));
            let mine = mine.unwrap_or_else(|| panic!("{above:?}"));
            // `C:`, to open as `C:\`, which has nothing above it but this list.
            assert!(mine.folder && mine.name.ends_with(':'), "{mine:?}");
            assert_eq!(mine.path.parent(), None);
        } else {
            assert_eq!(above, []);
        }
    }
}
