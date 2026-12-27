//! Keeps the presence shown for other people current.
//!
//! Teams pushes presence over realtime, but the personal path gets no push at all and the work
//! path drops one while it reconnects, so a status read once could stay on screen until the app
//! restarted. While the window is active and the connection is online, a tick re-asks for the
//! people the window shows; coming back to the window asks again right away.

use std::time::Duration;

use gpui_kit::*;

use crate::app_state::{AppState, Selection};
use crate::backend::ConnectionState;

/// How often an active window re-reads the presence of the people it shows.
pub const PRESENCE_REFRESH_INTERVAL: Duration = Duration::from_secs(30);

impl AppState {
    /// Starts the presence refresh once, when the engine or the personal session comes up.
    pub(crate) fn start_presence_refresh(&mut self, cx: &mut Context<Self>) {
        if self.presence_refresh_started {
            return;
        }
        self.presence_refresh_started = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(PRESENCE_REFRESH_INTERVAL)
                    .await;
                if this
                    .update(cx, |state, cx| state.refresh_presence_now(cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    /// The window came to the front or went behind another one: refresh now, and hold the tick
    /// while it is in the background.
    pub fn set_window_active(&mut self, active: bool, cx: &mut Context<Self>) {
        self.window_active = active;
        if active {
            self.refresh_presence_now(cx);
        }
    }

    /// Asks for the presence of the roster on screen, unless the window is in the background or
    /// the connection is down: nothing would answer it.
    pub(crate) fn refresh_presence_now(&mut self, cx: &mut Context<Self>) {
        if !self.window_active || self.connection != ConnectionState::Online {
            return;
        }
        let roster = self.presence_roster();
        if !roster.is_empty() {
            self.request_presence(roster, cx);
        }
    }

    /// The people whose status this window shows: everyone waiting for a first answer, the
    /// followed people, and the members of the open chat.
    fn presence_roster(&self) -> Vec<String> {
        let mut ids = self.directory.waiting_presence_ids();
        ids.extend(
            self.followed_presence
                .iter()
                .map(|person| person.user_id.clone()),
        );
        if let Some(Selection::Chat(chat_id)) = &self.selection
            && let Some(chat) = self.sidebar.chats.iter().find(|chat| &chat.id == chat_id)
        {
            ids.extend(
                chat.members
                    .iter()
                    .filter_map(|member| member.user_id.clone()),
            );
        }
        ids.retain(|user_id| !user_id.is_empty() && !store::is_bot_id(user_id));
        ids.sort();
        ids.dedup();
        ids
    }
}
