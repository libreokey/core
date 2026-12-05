//! Authentication, server handshake, table browser, and friend-table (`OKY-XXXX`) messages.

use libreokey_101::Okey101Config;
use libreokey_achievements::RarestBadgeSelection;
use libreokey_classic::ClassicConfig;
use libreokey_core::{PlayMode, Seat, VariantId};
use serde::{Deserialize, Serialize};

use crate::envelope::{AccountId, ReconnectToken, RoomCode, SessionToken, TableId};

/// Default per-turn timeout in seconds for online tables.
pub const DEFAULT_TURN_TIMEOUT_SECS: u16 = 30;

/// Client operating system / runtime platform reported during the initial handshake.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClientPlatform {
    /// Desktop Linux client.
    Linux,
    /// Desktop Windows client.
    Windows,
    /// Desktop macOS client.
    MacOs,
    /// Native Android client.
    Android,
    /// Browser / WebAssembly client.
    Web,
    /// Any other platform or custom community client.
    Other,
}

/// Initial client handshake announcing platform, version, locale, and device fingerprint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    /// Client platform category.
    pub client_platform: ClientPlatform,
    /// Semantic client version string (e.g. `"0.1.0"`).
    pub client_version: String,
    /// Preferred BCP-47 locale tag (e.g. `"tr-TR"`, `"en-US"`).
    pub locale: String,
    /// Privacy-preserving salted hash identifying the client installation/device.
    pub device_fingerprint: String,
}

/// Server handshake response advertising capabilities, Proof-of-Work difficulty, and policies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerHello {
    /// Human-readable server display name (e.g. `"LibreOkey Official EU-1"` or self-hosted name).
    pub server_name: String,
    /// Semantic server version string.
    pub server_version: String,
    /// `true` for the official LibreOkey server; `false` for community self-hosted instances.
    pub is_official: bool,
    /// Okey variants enabled on this server (e.g. `classic`, `okey101`).
    pub supported_variants: Vec<VariantId>,
    /// Leading-zero bit difficulty required for account registration Proof-of-Work (`0` = disabled).
    pub pow_difficulty: u8,
    /// Number of inactive days after which dormant accounts may be purged.
    pub inactive_account_ttl_days: u16,
}

/// Client request to register a new email-free account protected by Proof-of-Work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegisterAccount {
    /// Desired unique username.
    pub username: String,
    /// Account password (transmitted over TLS and hashed server-side with Argon2id).
    pub password: String,
    /// Proof-of-Work nonce solving the server's challenge difficulty.
    pub pow_nonce: u64,
    /// Privacy-preserving client device fingerprint.
    pub device_fingerprint: String,
}

/// Server confirmation for a newly registered account, including a one-time recovery code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegisteredAccount {
    /// Server-assigned account identifier.
    pub account_id: AccountId,
    /// Canonical registered username.
    pub username: String,
    /// Active session token for subsequent authenticated requests.
    pub session_token: SessionToken,
    /// One-time high-entropy recovery code the user should store offline for password recovery.
    pub recovery_code: String,
}

/// Client request to authenticate an existing account with username and password.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoginAccount {
    /// Account username.
    pub username: String,
    /// Account password.
    pub password: String,
    /// Privacy-preserving client device fingerprint.
    pub device_fingerprint: String,
}

/// Server confirmation of an authenticated or resumed session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Authenticated {
    /// Authenticated account identifier.
    pub account_id: AccountId,
    /// Canonical account username.
    pub username: String,
    /// Active session token (may be rotated on resume/login).
    pub session_token: SessionToken,
    /// Player's rarest server-verified online achievement badge, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rarest_badge: Option<RarestBadgeSelection>,
}

/// Client request to reset an account's password using its offline recovery code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoverAccount {
    /// Target account username.
    pub username: String,
    /// Offline recovery code issued at registration or previous recovery.
    pub recovery_code: String,
    /// New replacement password.
    pub new_password: String,
    /// Privacy-preserving client device fingerprint.
    pub device_fingerprint: String,
}

/// Client request to resume an existing authenticated session using a stored token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResumeSession {
    /// Previously issued session bearer token.
    pub session_token: SessionToken,
    /// Privacy-preserving client device fingerprint.
    pub device_fingerprint: String,
}

/// Matchmaking and visibility classification for an online table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TableKind {
    /// Publicly listed casual/unranked table in the table browser.
    PublicCasual,
    /// Private or shareable friend table joined via an `OKY-XXXX` room code.
    FriendTable,
    /// Competitive ranked table subject to anti-collusion and training-match rules.
    Ranked,
}

/// Variant and rule configuration applied to a table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableRuleConfig {
    /// Target Okey variant identifier (`"classic"`, `"okey101"`, etc.).
    pub variant_id: VariantId,
    /// 4-player Solo (`Tekli`) or 2v2 Partnership (`Ortili`) play mode.
    pub play_mode: PlayMode,
    /// Klasik (Düz) Okey rule configuration when `variant_id == "classic"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub classic_config: Option<ClassicConfig>,
    /// 101 Okey rule configuration when `variant_id == "okey101"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub okey101_config: Option<Okey101Config>,
    /// Whether unoccupied seats should be filled with AI bots when the match starts.
    pub fill_empty_with_ai: bool,
    /// Optional AI difficulty label (e.g. `"easy"`, `"medium"`, `"hard"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai_difficulty: Option<String>,
    /// Maximum seconds allowed per active player turn before auto-play / timeout handling.
    pub turn_timeout_secs: u16,
}

impl TableRuleConfig {
    /// Builds a [`TableRuleConfig`] for Klasik (Düz) Okey using `config`.
    pub fn classic(config: ClassicConfig) -> Self {
        let play_mode = config.play_mode;
        Self {
            variant_id: VariantId::new(VariantId::CLASSIC)
                .expect("VariantId::CLASSIC is always a valid variant identifier"),
            play_mode,
            classic_config: Some(config),
            okey101_config: None,
            fill_empty_with_ai: true,
            ai_difficulty: Some("medium".to_owned()),
            turn_timeout_secs: DEFAULT_TURN_TIMEOUT_SECS,
        }
    }

    /// Builds a [`TableRuleConfig`] for 101 Okey using `config`.
    pub fn okey101(config: Okey101Config) -> Self {
        let play_mode = config.play_mode;
        Self {
            variant_id: VariantId::new(VariantId::OKEY_101)
                .expect("VariantId::OKEY_101 is always a valid variant identifier"),
            play_mode,
            classic_config: None,
            okey101_config: Some(config),
            fill_empty_with_ai: true,
            ai_difficulty: Some("medium".to_owned()),
            turn_timeout_secs: DEFAULT_TURN_TIMEOUT_SECS,
        }
    }
}

/// Query filter used by clients browsing open tables in the lobby.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableBrowserFilter {
    /// Restrict results to a single Okey variant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_id: Option<VariantId>,
    /// Restrict results to Solo or 2v2 Partnership tables.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub play_mode: Option<PlayMode>,
    /// Restrict results to a specific [`TableKind`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<TableKind>,
    /// Exclude tables with no open human seats.
    #[serde(default)]
    pub hide_full: bool,
    /// Exclude tables whose match is already in progress.
    #[serde(default)]
    pub hide_in_progress: bool,
    /// Exclude password-protected tables.
    #[serde(default)]
    pub hide_password_protected: bool,
    /// Optional case-insensitive substring search across table name or host username.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search_query: Option<String>,
}

/// Compact lobby browser row describing an available table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableSummary {
    /// Unique table identifier.
    pub table_id: TableId,
    /// Optional shareable `OKY-XXXX` room code (present for friend tables).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_code: Option<RoomCode>,
    /// Display name chosen by the host.
    pub name: String,
    /// Casual, friend, or ranked table classification.
    pub kind: TableKind,
    /// Active Okey variant identifier.
    pub variant_id: VariantId,
    /// Solo or 2v2 Partnership play mode.
    pub play_mode: PlayMode,
    /// Number of currently seated human players (`0..=4`).
    pub human_count: u8,
    /// Number of currently seated AI bots (`0..=4`).
    pub ai_count: u8,
    /// Whether joining this table requires a password.
    pub has_password: bool,
    /// Whether the match has already started.
    pub in_progress: bool,
    /// Display username of the current table host.
    pub host_username: String,
}

/// Occupant currently assigned to a single seat around a table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SeatOccupant {
    /// Seat is vacant and open for a player or AI bot.
    Empty,
    /// Seat is occupied by a human player account.
    Human {
        /// Account identifier of the seated player.
        account_id: AccountId,
        /// Public username displayed at the table.
        username: String,
        /// `true` if the player's network connection is currently active.
        connected: bool,
        /// Rarest server-verified online achievement badge displayed beside the player's name.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rarest_badge: Option<RarestBadgeSelection>,
    },
    /// Seat is controlled by a server-side AI bot.
    AiBot {
        /// AI difficulty tier label (e.g. `"easy"`, `"medium"`, `"hard"`).
        difficulty: String,
        /// Original human account temporarily replaced by this AI after disconnect grace expiry.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        replacing_account_id: Option<AccountId>,
    },
}

/// Pairing of a table [`Seat`] with its current [`SeatOccupant`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatOccupancy {
    /// Seat position (`South`, `East`, `North`, `West`).
    pub seat: Seat,
    /// Current occupant at [`Self::seat`].
    pub occupant: SeatOccupant,
}

/// Complete lobby and seating snapshot of a table shared with seated participants.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableSnapshot {
    /// Unique table identifier.
    pub table_id: TableId,
    /// Optional shareable `OKY-XXXX` room code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_code: Option<RoomCode>,
    /// Display name of the table.
    pub name: String,
    /// Casual, friend, or ranked table classification.
    pub kind: TableKind,
    /// Variant and gameplay rules configured for this table.
    pub rules: TableRuleConfig,
    /// Whether the table requires a join password.
    pub has_password: bool,
    /// `true` once the match is actively underway.
    pub in_progress: bool,
    /// Account identifier of the current table host.
    pub host_account_id: AccountId,
    /// Occupancy state for all four seats in [`Seat::ALL`] order.
    pub seats: [SeatOccupancy; 4],
}

impl TableSnapshot {
    /// Derives a lobby [`TableSummary`] from this full table snapshot.
    pub fn summary(&self) -> TableSummary {
        let mut human_count = 0_u8;
        let mut ai_count = 0_u8;
        let mut host_username = String::new();

        for entry in &self.seats {
            match &entry.occupant {
                SeatOccupant::Empty => {}
                SeatOccupant::Human {
                    account_id,
                    username,
                    ..
                } => {
                    human_count += 1;
                    if account_id == &self.host_account_id {
                        host_username = username.clone();
                    }
                }
                SeatOccupant::AiBot { .. } => {
                    ai_count += 1;
                }
            }
        }

        TableSummary {
            table_id: self.table_id.clone(),
            room_code: self.room_code.clone(),
            name: self.name.clone(),
            kind: self.kind,
            variant_id: self.rules.variant_id.clone(),
            play_mode: self.rules.play_mode,
            human_count,
            ai_count,
            has_password: self.has_password,
            in_progress: self.in_progress,
            host_username,
        }
    }
}

/// Client request to fetch tables matching a [`TableBrowserFilter`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListTables {
    /// Filter criteria applied by the server.
    #[serde(default)]
    pub filter: TableBrowserFilter,
}

/// Server response containing matching lobby table summaries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableList {
    /// Matching table rows.
    pub tables: Vec<TableSummary>,
}

/// Client request to create and join a new online table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateTable {
    /// Human-readable display name for the table.
    pub name: String,
    /// Table kind (`PublicCasual`, `FriendTable`, or `Ranked`).
    pub kind: TableKind,
    /// Optional password protecting entry to this table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    /// Variant and gameplay rules for the table.
    pub rules: TableRuleConfig,
}

/// Client request to join an existing table by its [`TableId`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoinTable {
    /// Identifier of the table to join.
    pub table_id: TableId,
    /// Optional password if the table is password-protected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
}

/// Client request to join a friend table using its `OKY-XXXX` [`RoomCode`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoinByRoomCode {
    /// Shareable `OKY-XXXX` room code.
    pub room_code: RoomCode,
    /// Optional password if the host protected the friend table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
}

/// Client request to leave a currently joined table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeaveTable {
    /// Identifier of the table being left.
    pub table_id: TableId,
}

/// Host-only client request to start the match at a waiting table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartTableMatch {
    /// Identifier of the table to start.
    pub table_id: TableId,
}

/// Server confirmation sent to a player who created or joined a table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableJoined {
    /// Full snapshot of the joined table.
    pub table: TableSnapshot,
    /// Seat assigned to the joining player.
    pub your_seat: Seat,
    /// Scoped reconnect token allowing the player to reclaim [`Self::your_seat`] after disconnect.
    pub reconnect_token: ReconnectToken,
}

/// Server push broadcast whenever a table's seating, room code, host, or status changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableUpdated {
    /// Latest full snapshot of the table.
    pub table: TableSnapshot,
}

/// Server confirmation that the player has left a table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableLeft {
    /// Identifier of the table the player left.
    pub table_id: TableId,
}
