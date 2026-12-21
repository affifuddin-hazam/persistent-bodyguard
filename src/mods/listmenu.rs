//! The game's own list menu (2026-12-21): the vertical list a fridge or a cupboard opens, (A) on the highlighted row,
//! BACK (B) at the bottom right, with our own rows. Drawn by the game, so nothing of ours is laid over its UI.
//!
//! Ported from VISE's `scripts/lib/list_menu_helpers.luau` (MIT License, Copyright (c) 2026 letilav0): the natives, in
//! order, and what it learned in game. A row's words must be a game text label, so each row borrows one label from
//! [`POOL`] (labels.rs) while the list is open and gives it back on close; rows sharing one label did not keep their own
//! words. No native reads the highlight back: the game moves it on each press and wraps, so we follow the presses and
//! set it again once the buttons are quiet. The game never closes the list on A or B; we do. Gameplay input is off
//! while it is open. The game shows about three rows at a time around the highlight.

use super::labels;
use super::natives::{self, Vec3, native};
use super::people::joaat;

/// Labels lent to rows, in this order (VISE's pool, less INTERACT_DEFUSE: a guard's aim-menu row we rename).
const POOL: [&str; 11] = [
    "INTERACT_THREATEN",
    "INTERACT_INTIMIDATE",
    "INTERACT_LOOT",
    "INTERACT_ROB",
    "INTERACT_INSPECT",
    "INTERACT_SEARCH",
    "INTERACT_SELL",
    "INTERACT_GIVE",
    "INTERACT_HELP",
    "INTERACT_BUY",
    "INTERACT_DRINK",
];

/// The most rows in one list (one label each).
pub(super) const MOST_ROWS: usize = POOL.len();

const UP: &str = "INPUT_GAME_MENU_UP";
const DOWN: &str = "INPUT_GAME_MENU_DOWN";
const ACCEPT: &str = "INPUT_GAME_MENU_ACCEPT";
const CANCEL: &str = "INPUT_GAME_MENU_CANCEL";

/// Ticks of quiet buttons before the highlight is set again (VISE's numbers).
const QUIET_AFTER_PRESS: i32 = 15;
const QUIET_AFTER_OPEN: i32 = 5;

/// What a tick of the list brought.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Event {
    /// A on this row (0-based); the list closed.
    Picked(usize),
    /// B; the list closed.
    Back,
}

#[derive(Default)]
pub(super) struct ListMenu {
    open: bool,
    rows: usize,
    highlight: usize,
    /// Ticks until the highlight is set again; negative: none.
    sync_in: i32,
    /// Labels lent to the open list's rows.
    lent: Vec<u32>,
    /// Up, down, accept, cancel down on the last tick.
    was_down: [bool; 4],
}

/// Whether this game has every native the list needs.
pub(super) fn usable() -> bool {
    labels::ready()
        && [
            natives::TASK_CLEAR_LIST_MENU_ITEMS,
            natives::CREATE_LOCALIZED_TEXT,
            natives::INSERT_LIST_MENU_ITEM,
            natives::SET_ENTITY_LIST_MENU_HIGHLIGHT,
            natives::OPEN_LIST_MENU_AT_COORDS,
            natives::CLOSE_LIST_MENU,
            natives::IS_CONTROL_PRESSED,
        ]
        .into_iter()
        .all(natives::has)
}

fn down() -> [bool; 4] {
    [UP, DOWN, ACCEPT, CANCEL].map(|name| {
        let held: bool = native!(natives::IS_CONTROL_PRESSED, 0i32, joaat(name));
        held
    })
}

impl ListMenu {
    pub(super) fn is_open(&self) -> bool {
        self.open
    }

    /// Opens the list with `rows` (our words, at most [`MOST_ROWS`]), `first` highlighted. False when it can't.
    pub(super) fn open(&mut self, rows: &[String], first: usize) -> bool {
        self.close();
        if rows.is_empty() || rows.len() > MOST_ROWS || !usable() {
            tracing::info!(rows = rows.len(), usable = usable(), "persistent bodyguards: list menu: not opened");
            return false;
        }
        // Once a run: which pool labels the game has (a page that can't open is explained in the log).
        static LOGGED: std::sync::Once = std::sync::Once::new();
        LOGGED.call_once(|| {
            let found: Vec<(&str, bool)> = POOL.iter().map(|n| (*n, labels::words(joaat(n)).is_some())).collect();
            tracing::info!(?found, "persistent bodyguards: list menu labels");
        });
        let mut pool = POOL.iter().map(|n| joaat(n));
        for words in rows {
            // The next label the game has (labels::set is false for one it doesn't).
            let Some(label) = pool.by_ref().find(|l| labels::set(*l, words)) else {
                tracing::warn!(lent = self.lent.len(), "persistent bodyguards: list menu: out of labels");
                self.give_back();
                return false;
            };
            self.lent.push(label);
        }
        let () = native!(natives::TASK_CLEAR_LIST_MENU_ITEMS);
        for (i, label) in self.lent.iter().enumerate() {
            let text: u64 = native!(natives::CREATE_LOCALIZED_TEXT, 0i32, *label, 0u64);
            if text == 0 {
                tracing::warn!(row = i, "persistent bodyguards: list menu: the game made no text");
                let () = native!(natives::TASK_CLEAR_LIST_MENU_ITEMS);
                self.give_back();
                return false;
            }
            let () = native!(natives::INSERT_LIST_MENU_ITEM, text, true, true, true, -1i32);
        }
        let first = first.min(rows.len() - 1);
        let () = native!(natives::SET_ENTITY_LIST_MENU_HIGHLIGHT, first as i32);
        // At 0, 0, 0: a plain list mid-screen.
        let () = native!(natives::OPEN_LIST_MENU_AT_COORDS, Vec3::default(), 0.0f32, 0i32);
        self.open = true;
        self.rows = rows.len();
        self.highlight = first;
        // A button already down (the one that opened the list) is no press until let go.
        self.was_down = down();
        self.sync_in = QUIET_AFTER_OPEN;
        tracing::info!(rows = rows.len(), first, "persistent bodyguards: list menu: open");
        true
    }

    /// Every tick while open: the buttons followed; a pick or back closes it.
    pub(super) fn update(&mut self) -> Option<Event> {
        if !self.open {
            return None;
        }
        let now = down();
        let pressed: [bool; 4] = std::array::from_fn(|i| now[i] && !self.was_down[i]);
        self.was_down = now;
        if pressed[0] {
            self.highlight = (self.highlight + self.rows - 1) % self.rows;
            self.sync_in = QUIET_AFTER_PRESS;
        } else if pressed[1] {
            self.highlight = (self.highlight + 1) % self.rows;
            self.sync_in = QUIET_AFTER_PRESS;
        }
        let event = if pressed[2] {
            Some(Event::Picked(self.highlight))
        } else if pressed[3] {
            Some(Event::Back)
        } else {
            None
        };
        if event.is_some() {
            tracing::info!(?event, "persistent bodyguards: list menu");
            self.close();
            return event;
        }
        if self.sync_in > 0 {
            self.sync_in -= 1;
            if self.sync_in == 0 {
                self.sync_in = -1;
                let () = native!(natives::SET_ENTITY_LIST_MENU_HIGHLIGHT, self.highlight as i32);
            }
        }
        None
    }

    /// Takes the list away and gives its labels back.
    pub(super) fn close(&mut self) {
        if self.open {
            let () = native!(natives::CLOSE_LIST_MENU);
            self.open = false;
            self.sync_in = -1;
        }
        self.give_back();
    }

    fn give_back(&mut self) {
        for label in self.lent.drain(..) {
            labels::clear(label);
        }
    }
}
