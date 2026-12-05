//! Stable wire error codes and human-friendly localized error payloads.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

/// Stable `snake_case` wire error codes returned by LibreOkey servers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    // --- Protocol & Auth ---
    /// Client requested a protocol version unsupported by this server.
    UnsupportedProtocolVersion,
    /// Incoming frame could not be decoded or violated basic schema invariants.
    MalformedMessage,
    /// Action requires an authenticated session.
    Unauthorized,
    /// Previously issued session token has expired or been revoked.
    SessionExpired,
    /// Supplied username/password pair is invalid.
    InvalidCredentials,
    /// Requested username is already registered (payload may include available suggestions).
    UsernameTaken,
    /// Requested username failed length, character, or moderation validation.
    InvalidUsername,
    /// Account registration or sensitive endpoint requires solving a Proof-of-Work challenge.
    ProofOfWorkRequired,
    /// Submitted Proof-of-Work nonce did not satisfy the server's required difficulty.
    ProofOfWorkInvalid,
    /// Client exceeded request rate limits and should retry after `retry_after_ms`.
    RateLimited,
    /// Provided account recovery code is invalid or expired.
    InvalidRecoveryCode,

    // --- Lobby & Tables ---
    /// Target table identifier does not exist or has already closed.
    TableNotFound,
    /// Supplied friend-table room code is malformed or does not match an active table.
    RoomCodeInvalid,
    /// Table has no remaining empty seats to join.
    TableFull,
    /// Supplied table password did not match the host's configured password.
    WrongTablePassword,
    /// Player is already seated at another active table.
    AlreadyInTable,
    /// Operation is restricted to the current table host.
    NotTableHost,
    /// Requested seat cannot be occupied or reclaimed right now.
    SeatNotAvailable,
    /// Requested Okey variant is not enabled on this server.
    VariantNotSupported,

    // --- Gameplay ---
    /// Action was submitted out of turn.
    NotYourTurn,
    /// Action violated the active Okey variant's game rules.
    IllegalMove,
    /// Action payload belonged to a different Okey variant than the active table.
    InvalidActionForVariant,
    /// Match or round has already finished and accepts no further gameplay actions.
    MatchAlreadyFinished,
    /// Authenticated player is not seated at the specified table.
    PlayerNotSeated,

    // --- Reconnect & Connection ---
    /// Reconnect token did not match the table or seat.
    ReconnectTokenInvalid,
    /// Grace window for reclaiming the disconnected seat has elapsed.
    ReconnectWindowExpired,
    /// Disconnected seat has already been permanently handed over to AI / closed.
    SeatReplacedByAi,

    // --- Quick Chat ---
    /// Player attempted to send quick chat before the anti-spam cooldown elapsed.
    ChatCooldownActive,
    /// Sender is currently muted by the server or moderation rules.
    ChatSenderMuted,
    /// Submitted quick-chat phrase is not permitted.
    InvalidChatPhrase,

    // --- Ranked & Anti-Cheat ---
    /// Players sharing the same network/IP cannot match together at Ranked tables.
    SameNetworkRankedRestricted,
    /// Players sharing the same device fingerprint cannot match together at Ranked tables.
    SameDeviceRankedRestricted,
    /// Player must complete the required clean unranked/training matches before joining Ranked.
    TrainingMatchesRequired,
    /// Account is temporarily or permanently restricted from Ranked matchmaking.
    MatchmakingRestricted,
}

impl ErrorCode {
    /// Complete list of all [`ErrorCode`] variants in declaration order.
    pub const ALL: [Self; 34] = [
        Self::UnsupportedProtocolVersion,
        Self::MalformedMessage,
        Self::Unauthorized,
        Self::SessionExpired,
        Self::InvalidCredentials,
        Self::UsernameTaken,
        Self::InvalidUsername,
        Self::ProofOfWorkRequired,
        Self::ProofOfWorkInvalid,
        Self::RateLimited,
        Self::InvalidRecoveryCode,
        Self::TableNotFound,
        Self::RoomCodeInvalid,
        Self::TableFull,
        Self::WrongTablePassword,
        Self::AlreadyInTable,
        Self::NotTableHost,
        Self::SeatNotAvailable,
        Self::VariantNotSupported,
        Self::NotYourTurn,
        Self::IllegalMove,
        Self::InvalidActionForVariant,
        Self::MatchAlreadyFinished,
        Self::PlayerNotSeated,
        Self::ReconnectTokenInvalid,
        Self::ReconnectWindowExpired,
        Self::SeatReplacedByAi,
        Self::ChatCooldownActive,
        Self::ChatSenderMuted,
        Self::InvalidChatPhrase,
        Self::SameNetworkRankedRestricted,
        Self::SameDeviceRankedRestricted,
        Self::TrainingMatchesRequired,
        Self::MatchmakingRestricted,
    ];

    /// Returns the stable `snake_case` wire string for this error code.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UnsupportedProtocolVersion => "unsupported_protocol_version",
            Self::MalformedMessage => "malformed_message",
            Self::Unauthorized => "unauthorized",
            Self::SessionExpired => "session_expired",
            Self::InvalidCredentials => "invalid_credentials",
            Self::UsernameTaken => "username_taken",
            Self::InvalidUsername => "invalid_username",
            Self::ProofOfWorkRequired => "proof_of_work_required",
            Self::ProofOfWorkInvalid => "proof_of_work_invalid",
            Self::RateLimited => "rate_limited",
            Self::InvalidRecoveryCode => "invalid_recovery_code",
            Self::TableNotFound => "table_not_found",
            Self::RoomCodeInvalid => "room_code_invalid",
            Self::TableFull => "table_full",
            Self::WrongTablePassword => "wrong_table_password",
            Self::AlreadyInTable => "already_in_table",
            Self::NotTableHost => "not_table_host",
            Self::SeatNotAvailable => "seat_not_available",
            Self::VariantNotSupported => "variant_not_supported",
            Self::NotYourTurn => "not_your_turn",
            Self::IllegalMove => "illegal_move",
            Self::InvalidActionForVariant => "invalid_action_for_variant",
            Self::MatchAlreadyFinished => "match_already_finished",
            Self::PlayerNotSeated => "player_not_seated",
            Self::ReconnectTokenInvalid => "reconnect_token_invalid",
            Self::ReconnectWindowExpired => "reconnect_window_expired",
            Self::SeatReplacedByAi => "seat_replaced_by_ai",
            Self::ChatCooldownActive => "chat_cooldown_active",
            Self::ChatSenderMuted => "chat_sender_muted",
            Self::InvalidChatPhrase => "invalid_chat_phrase",
            Self::SameNetworkRankedRestricted => "same_network_ranked_restricted",
            Self::SameDeviceRankedRestricted => "same_device_ranked_restricted",
            Self::TrainingMatchesRequired => "training_matches_required",
            Self::MatchmakingRestricted => "matchmaking_restricted",
        }
    }

    /// Returns the client localization (`i18n`) key for this error code.
    pub const fn i18n_key(self) -> &'static str {
        match self {
            Self::UnsupportedProtocolVersion => "error.protocol.unsupported_version",
            Self::MalformedMessage => "error.protocol.malformed_message",
            Self::Unauthorized => "error.auth.unauthorized",
            Self::SessionExpired => "error.auth.session_expired",
            Self::InvalidCredentials => "error.auth.invalid_credentials",
            Self::UsernameTaken => "error.auth.username_taken",
            Self::InvalidUsername => "error.auth.invalid_username",
            Self::ProofOfWorkRequired => "error.auth.pow_required",
            Self::ProofOfWorkInvalid => "error.auth.pow_invalid",
            Self::RateLimited => "error.protocol.rate_limited",
            Self::InvalidRecoveryCode => "error.auth.invalid_recovery_code",
            Self::TableNotFound => "error.lobby.table_not_found",
            Self::RoomCodeInvalid => "error.lobby.room_code_invalid",
            Self::TableFull => "error.lobby.table_full",
            Self::WrongTablePassword => "error.lobby.wrong_table_password",
            Self::AlreadyInTable => "error.lobby.already_in_table",
            Self::NotTableHost => "error.lobby.not_table_host",
            Self::SeatNotAvailable => "error.lobby.seat_not_available",
            Self::VariantNotSupported => "error.lobby.variant_not_supported",
            Self::NotYourTurn => "error.game.not_your_turn",
            Self::IllegalMove => "error.game.illegal_move",
            Self::InvalidActionForVariant => "error.game.invalid_action_for_variant",
            Self::MatchAlreadyFinished => "error.game.match_already_finished",
            Self::PlayerNotSeated => "error.game.player_not_seated",
            Self::ReconnectTokenInvalid => "error.reconnect.token_invalid",
            Self::ReconnectWindowExpired => "error.reconnect.window_expired",
            Self::SeatReplacedByAi => "error.reconnect.seat_replaced_by_ai",
            Self::ChatCooldownActive => "error.chat.cooldown_active",
            Self::ChatSenderMuted => "error.chat.sender_muted",
            Self::InvalidChatPhrase => "error.chat.invalid_phrase",
            Self::SameNetworkRankedRestricted => "error.ranked.same_network_restricted",
            Self::SameDeviceRankedRestricted => "error.ranked.same_device_restricted",
            Self::TrainingMatchesRequired => "error.ranked.training_matches_required",
            Self::MatchmakingRestricted => "error.ranked.matchmaking_restricted",
        }
    }

    /// Returns the default human-friendly Turkish message for this error code.
    pub const fn fallback_tr(self) -> &'static str {
        match self {
            Self::UnsupportedProtocolVersion => {
                "Uygulama sürümünüz bu sunucuyla uyumlu değil; lütfen güncelleyin."
            }
            Self::MalformedMessage => "Sunucu gönderilen isteği anlayamadı.",
            Self::Unauthorized => "Bu işlemi yapmak için önce giriş yapmalısınız.",
            Self::SessionExpired => "Oturumunuz sona erdi; lütfen yeniden giriş yapın.",
            Self::InvalidCredentials => "Kullanıcı adı veya parola hatalı.",
            Self::UsernameTaken => {
                "Bu kullanıcı adı alınmış; önerilen alternatiflerden birini seçebilirsiniz."
            }
            Self::InvalidUsername => {
                "Kullanıcı adı kurallara uymuyor; lütfen başka bir ad deneyin."
            }
            Self::ProofOfWorkRequired => "Devam etmek için kısa güvenlik doğrulaması gerekiyor.",
            Self::ProofOfWorkInvalid => {
                "Güvenlik doğrulaması geçersiz; lütfen işlemi yeniden deneyin."
            }
            Self::RateLimited => {
                "Çok fazla istek gönderdiniz; lütfen biraz bekleyip tekrar deneyin."
            }
            Self::InvalidRecoveryCode => "Kurtarma kodu geçersiz veya süresi dolmuş.",
            Self::TableNotFound => "Aradığınız masa bulunamadı veya kapatılmış.",
            Self::RoomCodeInvalid => "Oda kodu geçersiz; lütfen OKY-XXXX biçimini kontrol edin.",
            Self::TableFull => "Bu masa şu anda dolu.",
            Self::WrongTablePassword => "Masa parolası hatalı.",
            Self::AlreadyInTable => "Zaten başka bir masada oturuyorsunuz.",
            Self::NotTableHost => "Bu işlemi yalnızca masa kurucusu yapabilir.",
            Self::SeatNotAvailable => "Seçilen koltuk şu anda müsait değil.",
            Self::VariantNotSupported => "Bu oyun türü şu anda bu sunucuda desteklenmiyor.",
            Self::NotYourTurn => "Şu anda hamle sırası sizde değil.",
            Self::IllegalMove => "Bu hamle oyun kurallarına göre geçersiz.",
            Self::InvalidActionForVariant => "Gönderilen hamle bu masa türüyle uyumlu değil.",
            Self::MatchAlreadyFinished => "Bu maç sona erdi; artık hamle yapılamaz.",
            Self::PlayerNotSeated => "Bu masada oyuncu olarak yer almıyorsunuz.",
            Self::ReconnectTokenInvalid => "Yeniden bağlanma anahtarı geçersiz.",
            Self::ReconnectWindowExpired => {
                "Yeniden bağlanma süresi dolduğu için masaya geri dönülemedi."
            }
            Self::SeatReplacedByAi => "Koltuk geçici olarak yapay zekâya devredildi.",
            Self::ChatCooldownActive => "Kalıp sohbet göndermek için lütfen biraz bekleyin.",
            Self::ChatSenderMuted => "Sohbet gönderme izniniz şu anda kısıtlı.",
            Self::InvalidChatPhrase => "Seçilen kalıp sohbet ifadesi geçersiz.",
            Self::SameNetworkRankedRestricted => {
                "Aynı ağdaki oyuncular sıralamalı masalarda birlikte oynayamaz"
            }
            Self::SameDeviceRankedRestricted => {
                "Aynı cihazdaki hesaplar sıralamalı masalarda birlikte oynayamaz"
            }
            Self::TrainingMatchesRequired => {
                "Sıralamalı masalara katılmak için 10 temiz hazırlık maçı tamamlamalısınız."
            }
            Self::MatchmakingRestricted => "Hesabınız şu anda sıralamalı eşleştirme için kısıtlı.",
        }
    }

    /// Returns the default human-friendly English message for this error code.
    pub const fn fallback_en(self) -> &'static str {
        match self {
            Self::UnsupportedProtocolVersion => {
                "Your client version is not compatible with this server; please update."
            }
            Self::MalformedMessage => "The server could not understand the request.",
            Self::Unauthorized => "Please sign in before performing this action.",
            Self::SessionExpired => "Your session has expired; please sign in again.",
            Self::InvalidCredentials => "Incorrect username or password.",
            Self::UsernameTaken => {
                "That username is already taken; try one of the suggested alternatives."
            }
            Self::InvalidUsername => {
                "That username does not meet the naming rules; please try another."
            }
            Self::ProofOfWorkRequired => {
                "A short security verification check is required before continuing."
            }
            Self::ProofOfWorkInvalid => {
                "The security verification check was invalid; please try again."
            }
            Self::RateLimited => "Too many requests; please wait a moment and try again.",
            Self::InvalidRecoveryCode => "The recovery code is invalid or expired.",
            Self::TableNotFound => "The requested table was not found or has already closed.",
            Self::RoomCodeInvalid => "Invalid room code; please check the OKY-XXXX format.",
            Self::TableFull => "This table is currently full.",
            Self::WrongTablePassword => "Incorrect table password.",
            Self::AlreadyInTable => "You are already seated at another active table.",
            Self::NotTableHost => "Only the table host can perform this action.",
            Self::SeatNotAvailable => "That seat is not currently available.",
            Self::VariantNotSupported => "This game variant is not supported on this server.",
            Self::NotYourTurn => "It is not your turn to act.",
            Self::IllegalMove => "That move is not legal under the active game rules.",
            Self::InvalidActionForVariant => {
                "The submitted action does not match this table's game variant."
            }
            Self::MatchAlreadyFinished => "This match has already finished.",
            Self::PlayerNotSeated => "You are not seated at this table.",
            Self::ReconnectTokenInvalid => "The reconnect token is invalid.",
            Self::ReconnectWindowExpired => {
                "The reconnect window has expired and the seat can no longer be reclaimed."
            }
            Self::SeatReplacedByAi => "Your seat has been taken over by an AI bot.",
            Self::ChatCooldownActive => "Please wait a moment before sending another quick chat.",
            Self::ChatSenderMuted => "You are currently muted from sending quick chat.",
            Self::InvalidChatPhrase => "The selected quick-chat phrase is invalid.",
            Self::SameNetworkRankedRestricted => {
                "Players on the same network cannot play together at ranked tables"
            }
            Self::SameDeviceRankedRestricted => {
                "Accounts on the same device cannot play together at ranked tables"
            }
            Self::TrainingMatchesRequired => {
                "You must complete 10 clean training matches before joining ranked tables."
            }
            Self::MatchmakingRestricted => {
                "Your account is currently restricted from ranked matchmaking."
            }
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Structured, human-friendly wire error payload returned in [`crate::ServerMessage::Error`].
///
/// Clients should resolve [`Self::i18n_key`] against their active locale dictionary using
/// [`Self::details`] for parameter interpolation, falling back to [`Self::fallback_tr`] or
/// [`Self::fallback_en`] if a translation key is not yet bundled.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtocolErrorPayload {
    /// Machine-readable stable wire error code.
    pub code: ErrorCode,
    /// Localization key for client i18n lookup (e.g. `"error.ranked.same_network_restricted"`).
    pub i18n_key: String,
    /// Human-friendly Turkish fallback text.
    pub fallback_tr: String,
    /// Human-friendly English fallback text.
    pub fallback_en: String,
    /// Optional backoff duration in milliseconds (e.g. rate limits or quick-chat cooldowns).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_after_ms: Option<u64>,
    /// Optional suggested alternatives (e.g. available usernames on [`ErrorCode::UsernameTaken`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub suggestions: Vec<String>,
    /// Structured interpolation parameters for client i18n templates (e.g. `remaining_matches = "4"`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub details: BTreeMap<String, String>,
}

impl ProtocolErrorPayload {
    /// Builds a [`ProtocolErrorPayload`] populated with the canonical `i18n_key`, Turkish, and
    /// English fallback messages for `code`.
    pub fn from_code(code: ErrorCode) -> Self {
        Self {
            code,
            i18n_key: code.i18n_key().to_owned(),
            fallback_tr: code.fallback_tr().to_owned(),
            fallback_en: code.fallback_en().to_owned(),
            retry_after_ms: None,
            suggestions: Vec::new(),
            details: BTreeMap::new(),
        }
    }

    /// Attaches a retry-after backoff hint in milliseconds.
    pub const fn with_retry_after_ms(mut self, retry_after_ms: u64) -> Self {
        self.retry_after_ms = Some(retry_after_ms);
        self
    }

    /// Attaches suggested alternatives (such as available usernames on [`ErrorCode::UsernameTaken`]).
    pub fn with_suggestions<I, S>(mut self, suggestions: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.suggestions = suggestions.into_iter().map(Into::into).collect();
        self
    }

    /// Attaches a structured key-value interpolation parameter for client localization.
    pub fn with_detail(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.details.insert(key.into(), value.into());
        self
    }

    /// Overrides the Turkish and English fallback strings while keeping `code` and `i18n_key`.
    pub fn with_fallback_messages(
        mut self,
        fallback_tr: impl Into<String>,
        fallback_en: impl Into<String>,
    ) -> Self {
        self.fallback_tr = fallback_tr.into();
        self.fallback_en = fallback_en.into();
        self
    }
}

impl From<ErrorCode> for ProtocolErrorPayload {
    fn from(code: ErrorCode) -> Self {
        Self::from_code(code)
    }
}
