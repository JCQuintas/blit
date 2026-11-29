//! Step 0 state spike (PLAN.md §7, decision D12): a 5,000-card virtualized grid plus a ticking
//! seek bar, with render counters, to see exactly which views re-render on a position tick and
//! on one card's watched toggle.
//!
//! args: (default)     every child view embedded with `.cached(..)` (grid, cards, seek bar)
//!       --cards-only  cards and seek bar cached, the grid view itself uncached
//!       --no-cache    all child views uncached (plain `.child(entity)`)
//!       --shot PATH   screenshot the window after the first render
//! Prints one JSON line per phase, then quits.

use gpui::{
    App, AsyncWindowContext, Bounds, Context, Entity, ScrollStrategy, StyleRefinement,
    TitlebarOptions, UniformListScrollHandle, WeakEntity, Window, WindowBounds, WindowOptions, div,
    hsla, point, prelude::*, px, relative, rgb, size, uniform_list,
};
use std::{cell::Cell, path::PathBuf, rc::Rc, time::Duration};

const CARDS: usize = 5000;
const COLUMNS: usize = 8;
const CARD_W: f32 = 140.;
const CARD_H: f32 = 180.;
const GAP: f32 = 8.;

/// How many times each kind of `render` (or list row builder) ran since the last report.
#[derive(Default)]
struct Counters {
    root: Cell<usize>,
    grid: Cell<usize>,
    rows_built: Cell<usize>,
    cards: Cell<usize>,
    seek_bar: Cell<usize>,
}

fn bump(counter: &Cell<usize>) {
    counter.set(counter.get() + 1);
}

impl Counters {
    fn report(&self, phase: &str, mode: &str) {
        println!(
            "{{\"mode\":\"{mode}\",\"phase\":\"{phase}\",\"root\":{},\"grid\":{},\"rows_built\":{},\"cards\":{},\"seek_bar\":{}}}",
            self.root.take(),
            self.grid.take(),
            self.rows_built.take(),
            self.cards.take(),
            self.seek_bar.take(),
        );
    }
}

/// Hot state, read only by [`SeekBar`].
struct Position(f32);

struct SeekBar {
    position: Entity<Position>,
    counters: Rc<Counters>,
}

impl Render for SeekBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        bump(&self.counters.seek_bar);
        let fraction = self.position.read(cx).0;
        div().size_full().flex().items_center().px_4().child(
            div()
                .w_full()
                .h(px(8.))
                .rounded_full()
                .bg(gpui::white().opacity(0.2))
                .child(
                    div()
                        .h_full()
                        .w(relative(fraction))
                        .rounded_full()
                        .bg(rgb(0x3b82f6)),
                ),
        )
    }
}

/// One card owns its own watched state, so toggling it notifies only this entity.
struct Card {
    index: usize,
    watched: bool,
    counters: Rc<Counters>,
}

impl Render for Card {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        bump(&self.counters.cards);
        div()
            .size_full()
            .rounded_md()
            .bg(hsla((self.index % 36) as f32 / 36., 0.45, 0.32, 1.))
            .p_2()
            .flex()
            .flex_col()
            .justify_end()
            .text_sm()
            .child(format!("Item {}", self.index))
            .when(self.watched, |card| card.child("watched"))
    }
}

struct Grid {
    cards: Rc<Vec<Entity<Card>>>,
    scroll: UniformListScrollHandle,
    cached: bool,
    counters: Rc<Counters>,
}

impl Render for Grid {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        bump(&self.counters.grid);
        let (cards, counters, cached) = (self.cards.clone(), self.counters.clone(), self.cached);
        uniform_list("grid", CARDS.div_ceil(COLUMNS), move |rows, _, _| {
            rows.map(|row| {
                bump(&counters.rows_built);
                let range = row * COLUMNS..((row + 1) * COLUMNS).min(CARDS);
                div()
                    .flex()
                    .gap(px(GAP))
                    .h(px(CARD_H + GAP))
                    .children(range.map(|index| {
                        let card = cards[index].clone();
                        let slot = div().w(px(CARD_W)).h(px(CARD_H));
                        if cached {
                            slot.child(card.cached(StyleRefinement::default().size_full()))
                        } else {
                            slot.child(card)
                        }
                    }))
            })
            .collect()
        })
        .track_scroll(&self.scroll)
        .size_full()
    }
}

struct Root {
    grid: Entity<Grid>,
    seek_bar: Entity<SeekBar>,
    /// "all", "cards-only" or "none": which child views are embedded with `.cached(..)`.
    mode: &'static str,
    counters: Rc<Counters>,
}

impl Render for Root {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        bump(&self.counters.root);
        let grid = div().flex_1().min_h_0().p_2();
        let bar = div().h(px(48.)).bg(gpui::black().opacity(0.4));
        let full = || StyleRefinement::default().size_full();
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x111827))
            .text_color(gpui::white())
            .child(if self.mode == "all" {
                grid.child(self.grid.clone().cached(full()))
            } else {
                grid.child(self.grid.clone())
            })
            .child(if self.mode != "none" {
                bar.child(self.seek_bar.clone().cached(full()))
            } else {
                bar.child(self.seek_bar.clone())
            })
    }
}

async fn sleep(cx: &AsyncWindowContext, ms: u64) {
    cx.background_executor()
        .timer(Duration::from_millis(ms))
        .await;
}

async fn script(
    this: WeakEntity<Root>,
    cx: &mut AsyncWindowContext,
    position: Entity<Position>,
    shot: Option<PathBuf>,
) {
    let Ok((counters, mode, grid)) = this.update(cx, |root, _| {
        (root.counters.clone(), root.mode, root.grid.clone())
    }) else {
        return;
    };
    sleep(cx, 1500).await;
    counters.report("initial render", mode);
    if let Some(path) = shot {
        this.update_in(cx, |_, window, _| {
            let b = window.bounds();
            let rect = format!(
                "-R{},{},{},{}",
                f32::from(b.origin.x),
                f32::from(b.origin.y),
                f32::from(b.size.width),
                f32::from(b.size.height)
            );
            std::process::Command::new("screencapture")
                .arg("-x")
                .arg(rect)
                .arg(path)
                .spawn()
                .ok();
        })
        .ok();
        sleep(cx, 500).await;
        counters.report("idle (screenshot)", mode);
    }

    for _ in 0..20 {
        position.update(cx, |position, cx| {
            position.0 = (position.0 + 0.01) % 1.;
            cx.notify();
        });
        sleep(cx, 250).await;
    }
    sleep(cx, 300).await;
    counters.report("20 position ticks", mode);

    let (cards, scroll) = grid.read_with(cx, |grid, _| (grid.cards.clone(), grid.scroll.clone()));
    cards[3].update(cx, |card, cx| {
        card.watched = !card.watched;
        cx.notify();
    });
    sleep(cx, 500).await;
    counters.report("1 watched toggle (visible card)", mode);

    cards[4000].update(cx, |card, cx| {
        card.watched = !card.watched;
        cx.notify();
    });
    sleep(cx, 500).await;
    counters.report("1 watched toggle (off-screen card)", mode);

    scroll.scroll_to_item(300, ScrollStrategy::Top);
    grid.update(cx, |_, cx| cx.notify());
    sleep(cx, 500).await;
    counters.report("jump to row 300", mode);

    cx.update(|_, cx| cx.quit()).ok();
}

fn main() {
    let flags: Vec<String> = std::env::args().skip(1).collect();
    let mode = if flags.iter().any(|flag| flag == "--no-cache") {
        "none"
    } else if flags.iter().any(|flag| flag == "--cards-only") {
        "cards-only"
    } else {
        "all"
    };
    let shot = flags
        .iter()
        .position(|flag| flag == "--shot")
        .and_then(|i| flags.get(i + 1))
        .map(PathBuf::from);
    gpui_platform::application().run(move |cx: &mut App| {
        let bounds = Bounds {
            origin: point(px(80.), px(80.)),
            size: size(px(1220.), px(800.)),
        };
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("blitfin grid spike".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| {
                cx.new(|cx| {
                    let counters = Rc::new(Counters::default());
                    let position = cx.new(|_| Position(0.));
                    let seek_bar = cx.new(|cx| {
                        cx.observe(&position, |_, _, cx| cx.notify()).detach();
                        SeekBar {
                            position: position.clone(),
                            counters: counters.clone(),
                        }
                    });
                    let cards = Rc::new(
                        (0..CARDS)
                            .map(|index| {
                                cx.new(|_| Card {
                                    index,
                                    watched: false,
                                    counters: counters.clone(),
                                })
                            })
                            .collect::<Vec<_>>(),
                    );
                    let grid = cx.new(|_| Grid {
                        cards,
                        scroll: UniformListScrollHandle::new(),
                        cached: mode != "none",
                        counters: counters.clone(),
                    });
                    cx.spawn_in(window, async move |this, cx| {
                        script(this, cx, position, shot).await
                    })
                    .detach();
                    Root {
                        grid,
                        seek_bar,
                        mode,
                        counters,
                    }
                })
            },
        )
        .expect("opening the spike window");
        cx.activate(true);
    });
}
