//! Shared client-server network protocol, versioned envelopes, and human-friendly i18n error codes
//! for LibreOkey.
//!
//! This crate defines the transport-agnostic JSON wire contract shared by the authoritative Rust
//! server (`libreokey/server`) and desktop/mobile clients (`libreokey/pc`, `libreokey/android`):
//! - **Envelopes & identifiers ([`envelope`])**: versioned [`ClientEnvelope`] / [`ServerEnvelope`]
//!   wrappers, [`PROTOCOL_VERSION`], validated [`RoomCode`] (`OKY-XXXX`), and JSON helpers
//!   ([`encode_json`], [`decode_json`]).
//! - **Localized error codes ([`error`])**: stable `snake_case` [`ErrorCode`] values and
//!   human-friendly [`ProtocolErrorPayload`] messages with `i18n_key`, Turkish/English fallbacks,
//!   username suggestions, cooldown hints, and Ranked anti-collusion explanations.
//! - **Auth, lobby & friend tables ([`lobby`])**: handshake, email-free Proof-of-Work account
//!   registration/recovery, table browser filtering, and `OKY-XXXX` friend-table join flows.
//! - **Gameplay & reconnect ([`game`])**: JSON-safe [`GameActionPayload`] DTOs converting cleanly
//!   to/from [`libreokey_classic::ClassicAction`] and [`libreokey_101::Okey101Action`], zero-leakage
//!   [`libreokey_view::PlayerView`] / [`libreokey_view::PlayerEvent`] sync, AI takeover/reclaim
//!   lifecycle, and server-verified achievement notifications.
//! - **Quick Chat & heartbeat ([`chat`])**: curated non-toxic [`QuickChatPhrase`] presets, per-seat
//!   muting, and connection liveness ping/pong frames.

pub mod chat;
pub mod envelope;
pub mod error;
pub mod game;
pub mod lobby;

use serde::{Deserialize, Serialize};

pub use chat::{
    DEFAULT_QUICK_CHAT_COOLDOWN_MS, HeartbeatPing, HeartbeatPong, MuteStateUpdated,
    QuickChatBroadcast, QuickChatPhrase, SendQuickChat, SetSeatMute,
};
pub use envelope::{
    AccountId, ClientEnvelope, PROTOCOL_VERSION, ProtocolError, ROOM_CODE_ALPHABET,
    ROOM_CODE_PREFIX, ROOM_CODE_SUFFIX_LEN, ReconnectToken, RequestId, RoomCode, ServerEnvelope,
    SessionToken, TableId, VersionedEnvelope, decode_json, encode_json,
};
pub use error::{ErrorCode, ProtocolErrorPayload};
pub use game::{
    AchievementsUnlocked, ClassicActionPayload, GameActionPayload, MatchEventsBroadcast,
    MatchStateSync, Okey101ActionPayload, PlayerConnectionChanged, ReconnectTable, Reconnected,
    SeatConnectionStatus, SubmitAction,
};
pub use lobby::{
    Authenticated, ClientPlatform, CreateTable, DEFAULT_TURN_TIMEOUT_SECS, Hello, JoinByRoomCode,
    JoinTable, LeaveTable, ListTables, LoginAccount, RecoverAccount, RegisterAccount,
    RegisteredAccount, ResumeSession, SeatOccupancy, SeatOccupant, ServerHello, StartTableMatch,
    TableBrowserFilter, TableJoined, TableKind, TableLeft, TableList, TableRuleConfig,
    TableSnapshot, TableSummary, TableUpdated,
};

/// Top-level message sent from a LibreOkey client to the server inside a [`ClientEnvelope`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
pub enum ClientMessage {
    /// Initial client capability and device handshake.
    Hello(Hello),
    /// Register a new email-free account with a Proof-of-Work nonce.
    RegisterAccount(RegisterAccount),
    /// Authenticate an existing account with username and password.
    LoginAccount(LoginAccount),
    /// Recover an account password using its offline recovery code.
    RecoverAccount(RecoverAccount),
    /// Resume an existing authenticated session with a stored bearer token.
    ResumeSession(ResumeSession),
    /// Query open tables matching a lobby browser filter.
    ListTables(ListTables),
    /// Create and join a new casual, friend, or ranked table.
    CreateTable(CreateTable),
    /// Join an existing table by its [`TableId`].
    JoinTable(JoinTable),
    /// Join a friend table using its `OKY-XXXX` [`RoomCode`].
    JoinByRoomCode(JoinByRoomCode),
    /// Leave a currently joined table.
    LeaveTable(LeaveTable),
    /// Start the match at a waiting table (host only).
    StartTableMatch(StartTableMatch),
    /// Submit a Klasik Okey or 101 Okey move during an active turn.
    SubmitAction(SubmitAction),
    /// Reclaim a seat at an active table after disconnecting.
    ReconnectTable(ReconnectTable),
    /// Send a curated quick-chat phrase to the table.
    SendQuickChat(SendQuickChat),
    /// Mute or unmute quick-chat broadcasts from a specific seat.
    SetSeatMute(SetSeatMute),
    /// Heartbeat ping for connection liveness and RTT tracking.
    HeartbeatPing(HeartbeatPing),
}

/// Top-level message sent from a LibreOkey server to a client inside a [`ServerEnvelope`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
pub enum ServerMessage {
    /// Server handshake response advertising supported variants and policies.
    ServerHello(ServerHello),
    /// Confirmation of newly registered account and one-time recovery code.
    RegisteredAccount(RegisteredAccount),
    /// Confirmation of login, recovery, or session resumption.
    Authenticated(Authenticated),
    /// Lobby browser list of matching tables.
    TableList(TableList),
    /// Confirmation of creating or joining a table with assigned seat and reconnect token.
    TableJoined(Box<TableJoined>),
    /// Broadcast whenever table seating, host, or status changes.
    TableUpdated(Box<TableUpdated>),
    /// Confirmation that the player left a table.
    TableLeft(TableLeft),
    /// Authoritative zero-information-leakage [`libreokey_view::PlayerView`] snapshot.
    MatchStateSync(MatchStateSync),
    /// Batch of viewer-redacted [`libreokey_view::PlayerEvent`] updates.
    MatchEventsBroadcast(MatchEventsBroadcast),
    /// Confirmation restoring full table and zero-leakage match view after reconnect.
    Reconnected(Box<Reconnected>),
    /// Notification of a seated player's disconnect grace, AI takeover, or reclaim status.
    PlayerConnectionChanged(PlayerConnectionChanged),
    /// Notification of newly unlocked server-verified achievements and updated rarest badge.
    AchievementsUnlocked(AchievementsUnlocked),
    /// Broadcast of a curated quick-chat phrase from a seated player.
    QuickChatBroadcast(QuickChatBroadcast),
    /// Confirmation of the recipient's active per-seat mute list.
    MuteStateUpdated(MuteStateUpdated),
    /// Heartbeat pong replying to [`ClientMessage::HeartbeatPing`].
    HeartbeatPong(HeartbeatPong),
    /// Structured, localized error payload explaining why a request was rejected.
    Error(ProtocolErrorPayload),
}

impl From<Hello> for ClientMessage {
    fn from(value: Hello) -> Self {
        Self::Hello(value)
    }
}

impl From<RegisterAccount> for ClientMessage {
    fn from(value: RegisterAccount) -> Self {
        Self::RegisterAccount(value)
    }
}

impl From<LoginAccount> for ClientMessage {
    fn from(value: LoginAccount) -> Self {
        Self::LoginAccount(value)
    }
}

impl From<RecoverAccount> for ClientMessage {
    fn from(value: RecoverAccount) -> Self {
        Self::RecoverAccount(value)
    }
}

impl From<ResumeSession> for ClientMessage {
    fn from(value: ResumeSession) -> Self {
        Self::ResumeSession(value)
    }
}

impl From<ListTables> for ClientMessage {
    fn from(value: ListTables) -> Self {
        Self::ListTables(value)
    }
}

impl From<CreateTable> for ClientMessage {
    fn from(value: CreateTable) -> Self {
        Self::CreateTable(value)
    }
}

impl From<JoinTable> for ClientMessage {
    fn from(value: JoinTable) -> Self {
        Self::JoinTable(value)
    }
}

impl From<JoinByRoomCode> for ClientMessage {
    fn from(value: JoinByRoomCode) -> Self {
        Self::JoinByRoomCode(value)
    }
}

impl From<LeaveTable> for ClientMessage {
    fn from(value: LeaveTable) -> Self {
        Self::LeaveTable(value)
    }
}

impl From<StartTableMatch> for ClientMessage {
    fn from(value: StartTableMatch) -> Self {
        Self::StartTableMatch(value)
    }
}

impl From<SubmitAction> for ClientMessage {
    fn from(value: SubmitAction) -> Self {
        Self::SubmitAction(value)
    }
}

impl From<ReconnectTable> for ClientMessage {
    fn from(value: ReconnectTable) -> Self {
        Self::ReconnectTable(value)
    }
}

impl From<SendQuickChat> for ClientMessage {
    fn from(value: SendQuickChat) -> Self {
        Self::SendQuickChat(value)
    }
}

impl From<SetSeatMute> for ClientMessage {
    fn from(value: SetSeatMute) -> Self {
        Self::SetSeatMute(value)
    }
}

impl From<HeartbeatPing> for ClientMessage {
    fn from(value: HeartbeatPing) -> Self {
        Self::HeartbeatPing(value)
    }
}

impl From<ServerHello> for ServerMessage {
    fn from(value: ServerHello) -> Self {
        Self::ServerHello(value)
    }
}

impl From<RegisteredAccount> for ServerMessage {
    fn from(value: RegisteredAccount) -> Self {
        Self::RegisteredAccount(value)
    }
}

impl From<Authenticated> for ServerMessage {
    fn from(value: Authenticated) -> Self {
        Self::Authenticated(value)
    }
}

impl From<TableList> for ServerMessage {
    fn from(value: TableList) -> Self {
        Self::TableList(value)
    }
}

impl From<TableJoined> for ServerMessage {
    fn from(value: TableJoined) -> Self {
        Self::TableJoined(Box::new(value))
    }
}

impl From<TableUpdated> for ServerMessage {
    fn from(value: TableUpdated) -> Self {
        Self::TableUpdated(Box::new(value))
    }
}

impl From<TableLeft> for ServerMessage {
    fn from(value: TableLeft) -> Self {
        Self::TableLeft(value)
    }
}

impl From<MatchStateSync> for ServerMessage {
    fn from(value: MatchStateSync) -> Self {
        Self::MatchStateSync(value)
    }
}

impl From<MatchEventsBroadcast> for ServerMessage {
    fn from(value: MatchEventsBroadcast) -> Self {
        Self::MatchEventsBroadcast(value)
    }
}

impl From<Reconnected> for ServerMessage {
    fn from(value: Reconnected) -> Self {
        Self::Reconnected(Box::new(value))
    }
}

impl From<PlayerConnectionChanged> for ServerMessage {
    fn from(value: PlayerConnectionChanged) -> Self {
        Self::PlayerConnectionChanged(value)
    }
}

impl From<AchievementsUnlocked> for ServerMessage {
    fn from(value: AchievementsUnlocked) -> Self {
        Self::AchievementsUnlocked(value)
    }
}

impl From<QuickChatBroadcast> for ServerMessage {
    fn from(value: QuickChatBroadcast) -> Self {
        Self::QuickChatBroadcast(value)
    }
}

impl From<MuteStateUpdated> for ServerMessage {
    fn from(value: MuteStateUpdated) -> Self {
        Self::MuteStateUpdated(value)
    }
}

impl From<HeartbeatPong> for ServerMessage {
    fn from(value: HeartbeatPong) -> Self {
        Self::HeartbeatPong(value)
    }
}

impl From<ProtocolErrorPayload> for ServerMessage {
    fn from(value: ProtocolErrorPayload) -> Self {
        Self::Error(value)
    }
}

impl From<ErrorCode> for ServerMessage {
    fn from(value: ErrorCode) -> Self {
        Self::Error(ProtocolErrorPayload::from_code(value))
    }
}
