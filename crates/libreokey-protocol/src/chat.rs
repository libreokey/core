//! Curated non-toxic Quick Chat (Kalıp Sohbet), per-seat muting, and connection heartbeat messages.

use std::fmt;
use std::str::FromStr;

use libreokey_core::Seat;
use serde::{Deserialize, Serialize};

use crate::envelope::{ProtocolError, TableId};

/// Recommended default anti-spam cooldown between quick-chat messages in milliseconds.
pub const DEFAULT_QUICK_CHAT_COOLDOWN_MS: u64 = 3_000;

/// Curated, non-toxic preset phrases allowed in LibreOkey's Quick Chat (`Kalıp Sohbet`).
///
/// Free-form text chat is intentionally excluded from the protocol to keep tables friendly,
/// accessible, and moderation-free.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuickChatPhrase {
    /// Friendly opening wish before or at the start of a round.
    GoodLuck,
    /// Complimenting an opponent's or partner's play.
    WellPlayed,
    /// Reacting positively to a strong draw, opening, or lay-off.
    NiceMove,
    /// Lighthearted reaction to a mistake.
    Oops,
    /// Polite nudge when a turn is taking a long time.
    HurryUp,
    /// Expressing gratitude (e.g. after a compliment or helpful partner move).
    Thanks,
    /// Sportsmanlike wrap-up at round or match end.
    GoodGame,
    /// Encouraging a partner in 2v2 Partnership (`Ortili`) mode.
    PartnerNice,
    /// Reacting to a narrow escape or close finish.
    CloseCall,
    /// Playful heads-up that the rack is almost ready to finish.
    WatchOut,
    /// Inviting the table to play another round or match.
    Rematch,
    /// Friendly farewell when leaving the table.
    Goodbye,
}

impl QuickChatPhrase {
    /// Complete list of all curated [`QuickChatPhrase`] presets in canonical display order.
    pub const ALL: [Self; 12] = [
        Self::GoodLuck,
        Self::WellPlayed,
        Self::NiceMove,
        Self::Oops,
        Self::HurryUp,
        Self::Thanks,
        Self::GoodGame,
        Self::PartnerNice,
        Self::CloseCall,
        Self::WatchOut,
        Self::Rematch,
        Self::Goodbye,
    ];

    /// Returns the stable `snake_case` wire slug for this preset phrase.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::GoodLuck => "good_luck",
            Self::WellPlayed => "well_played",
            Self::NiceMove => "nice_move",
            Self::Oops => "oops",
            Self::HurryUp => "hurry_up",
            Self::Thanks => "thanks",
            Self::GoodGame => "good_game",
            Self::PartnerNice => "partner_nice",
            Self::CloseCall => "close_call",
            Self::WatchOut => "watch_out",
            Self::Rematch => "rematch",
            Self::Goodbye => "goodbye",
        }
    }

    /// Returns the client localization (`i18n`) key for this quick-chat phrase.
    pub const fn i18n_key(self) -> &'static str {
        match self {
            Self::GoodLuck => "quick_chat.good_luck",
            Self::WellPlayed => "quick_chat.well_played",
            Self::NiceMove => "quick_chat.nice_move",
            Self::Oops => "quick_chat.oops",
            Self::HurryUp => "quick_chat.hurry_up",
            Self::Thanks => "quick_chat.thanks",
            Self::GoodGame => "quick_chat.good_game",
            Self::PartnerNice => "quick_chat.partner_nice",
            Self::CloseCall => "quick_chat.close_call",
            Self::WatchOut => "quick_chat.watch_out",
            Self::Rematch => "quick_chat.rematch",
            Self::Goodbye => "quick_chat.goodbye",
        }
    }

    /// Returns the default Turkish display text for this preset phrase.
    pub const fn tr(self) -> &'static str {
        match self {
            Self::GoodLuck => "Bol şans!",
            Self::WellPlayed => "Eline sağlık, güzel oynadın!",
            Self::NiceMove => "Harika hamle!",
            Self::Oops => "Eyvah, yanlış taş!",
            Self::HurryUp => "Sıra sende, acele edelim.",
            Self::Thanks => "Teşekkürler!",
            Self::GoodGame => "Güzel oyundu!",
            Self::PartnerNice => "Harikasın ortak!",
            Self::CloseCall => "Az kalsın gidiyordu!",
            Self::WatchOut => "Dikkat et, el hazır!",
            Self::Rematch => "Bir el daha?",
            Self::Goodbye => "Hoşça kalın, görüşürüz!",
        }
    }

    /// Returns the default English display text for this preset phrase.
    pub const fn en(self) -> &'static str {
        match self {
            Self::GoodLuck => "Good luck!",
            Self::WellPlayed => "Well played!",
            Self::NiceMove => "Nice move!",
            Self::Oops => "Oops, wrong tile!",
            Self::HurryUp => "Your turn, let's keep moving.",
            Self::Thanks => "Thanks!",
            Self::GoodGame => "Good game!",
            Self::PartnerNice => "Great job, partner!",
            Self::CloseCall => "That was a close call!",
            Self::WatchOut => "Watch out, almost there!",
            Self::Rematch => "One more round?",
            Self::Goodbye => "Goodbye, see you next time!",
        }
    }
}

impl fmt::Display for QuickChatPhrase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for QuickChatPhrase {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|phrase| phrase.as_str() == s)
            .ok_or_else(|| ProtocolError::UnknownQuickChatPhrase(s.to_owned()))
    }
}

/// Client request to broadcast a preset quick-chat phrase to the current table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendQuickChat {
    /// Identifier of the table.
    pub table_id: TableId,
    /// Selected curated quick-chat phrase.
    pub phrase: QuickChatPhrase,
}

/// Server broadcast delivering a quick-chat phrase to unmuted table participants.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickChatBroadcast {
    /// Identifier of the table.
    pub table_id: TableId,
    /// Seat that sent the phrase.
    pub from_seat: Seat,
    /// Display username of the sender.
    pub from_username: String,
    /// Curated phrase sent by [`Self::from_seat`].
    pub phrase: QuickChatPhrase,
    /// Server Unix timestamp in milliseconds when the phrase was accepted.
    pub sent_at_ms: u64,
}

/// Client request to mute or unmute quick-chat broadcasts from a specific seat at the table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetSeatMute {
    /// Identifier of the table.
    pub table_id: TableId,
    /// Seat whose quick-chat messages should be muted or unmuted.
    pub target_seat: Seat,
    /// `true` to mute quick-chat from [`Self::target_seat`]; `false` to unmute.
    pub muted: bool,
}

/// Server confirmation listing all seats currently muted by this client at a table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MuteStateUpdated {
    /// Identifier of the table.
    pub table_id: TableId,
    /// Complete set of seats currently muted for this recipient.
    pub muted_seats: Vec<Seat>,
}

/// Client heartbeat ping used for liveness detection and RTT estimation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeartbeatPing {
    /// Client monotonic or Unix timestamp in milliseconds echoed back by the server.
    pub client_time_ms: u64,
}

/// Server heartbeat response echoing [`HeartbeatPing::client_time_ms`] alongside server time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeartbeatPong {
    /// Original client timestamp from [`HeartbeatPing`].
    pub client_time_ms: u64,
    /// Authoritative server Unix timestamp in milliseconds.
    pub server_time_ms: u64,
}
