//! Protocol versioning, strongly typed wire identifiers, and JSON envelope encoding/decoding.

use std::fmt;
use std::str::FromStr;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{ClientMessage, ServerMessage};

/// Current LibreOkey client-server network protocol version.
pub const PROTOCOL_VERSION: u16 = 1;

/// Canonical prefix for all friend-table room codes (`OKY-XXXX`).
pub const ROOM_CODE_PREFIX: &str = "OKY-";

/// Required length of the random suffix in a friend-table [`RoomCode`].
pub const ROOM_CODE_SUFFIX_LEN: usize = 4;

/// Unambiguous uppercase alphanumeric alphabet permitted in [`RoomCode`] suffixes.
///
/// Deliberately excludes visually ambiguous characters (`0`, `O`, `1`, `I`, `L`).
pub const ROOM_CODE_ALPHABET: &str = "ABCDEFGHJKMNPQRSTUVWXYZ23456789";

/// Local protocol codec and validation errors returned by envelope and identifier helpers.
#[derive(Debug, Error)]
pub enum ProtocolError {
    /// Incoming envelope declared an unsupported protocol version.
    #[error("unsupported protocol version {received} (expected {expected})")]
    UnsupportedProtocolVersion {
        /// Protocol version supported by this build ([`PROTOCOL_VERSION`]).
        expected: u16,
        /// Protocol version received on the wire.
        received: u16,
    },
    /// A strongly typed identifier was empty or contained invalid whitespace/control characters.
    #[error(
        "invalid {kind} identifier '{value}': must be non-empty without whitespace or control characters"
    )]
    InvalidIdentifier {
        /// Human-readable identifier category (e.g. `"table_id"`, `"account_id"`).
        kind: &'static str,
        /// Rejected raw input value.
        value: String,
    },
    /// Friend-table room code did not match the `OKY-XXXX` unambiguous alphanumeric format.
    #[error(
        "invalid room code '{0}': expected OKY-XXXX with unambiguous uppercase alphanumeric characters"
    )]
    InvalidRoomCode(String),
    /// Quick-chat phrase slug did not match any known [`crate::QuickChatPhrase`].
    #[error("unknown quick-chat phrase '{0}'")]
    UnknownQuickChatPhrase(String),
    /// Attempted to convert a [`crate::GameActionPayload`] into the wrong variant's action type.
    #[error("action variant mismatch: expected '{expected_variant}', got '{actual_variant}'")]
    ActionVariantMismatch {
        /// Variant expected by the caller.
        expected_variant: &'static str,
        /// Variant carried by the payload.
        actual_variant: &'static str,
    },
    /// Underlying JSON serialization or deserialization failure.
    #[error("protocol json error: {0}")]
    Json(#[from] serde_json::Error),
}

fn validate_non_empty_id(kind: &'static str, raw: String) -> Result<String, ProtocolError> {
    if raw.is_empty() || raw.chars().any(|ch| ch.is_whitespace() || ch.is_control()) {
        return Err(ProtocolError::InvalidIdentifier { kind, value: raw });
    }
    Ok(raw)
}

/// Client-assigned monotonically increasing identifier for correlating requests and replies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RequestId(pub u64);

impl RequestId {
    /// Returns the raw `u64` request identifier.
    pub const fn value(self) -> u64 {
        self.0
    }
}

impl fmt::Display for RequestId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<u64> for RequestId {
    fn from(value: u64) -> Self {
        Self(value)
    }
}

/// Server-assigned stable identifier for a lobby or active game table.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct TableId(String);

impl TableId {
    /// Creates a validated [`TableId`].
    pub fn new(id: impl Into<String>) -> Result<Self, ProtocolError> {
        validate_non_empty_id("table_id", id.into()).map(Self)
    }

    /// Returns the table identifier as a string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for TableId {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for TableId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for TableId {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

impl TryFrom<String> for TableId {
    type Error = ProtocolError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<TableId> for String {
    fn from(value: TableId) -> Self {
        value.0
    }
}

/// Validated friend-table room code in canonical `OKY-XXXX` format.
///
/// Parsing trims surrounding whitespace and normalizes ASCII letters to uppercase before
/// validating the `OKY-` prefix and 4 unambiguous alphanumeric suffix characters from
/// [`ROOM_CODE_ALPHABET`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct RoomCode(String);

impl RoomCode {
    /// Parses and normalizes a friend-table room code into canonical `OKY-XXXX` form.
    ///
    /// Rejects codes with the wrong prefix, wrong length, or visually ambiguous characters
    /// (`0`, `O`, `1`, `I`, `L`).
    pub fn parse(raw: &str) -> Result<Self, ProtocolError> {
        let trimmed = raw.trim();
        let normalized = trimmed.to_ascii_uppercase();
        let Some(suffix) = normalized.strip_prefix(ROOM_CODE_PREFIX) else {
            return Err(ProtocolError::InvalidRoomCode(raw.to_owned()));
        };
        if suffix.len() != ROOM_CODE_SUFFIX_LEN {
            return Err(ProtocolError::InvalidRoomCode(raw.to_owned()));
        }
        let valid_suffix = suffix
            .as_bytes()
            .iter()
            .all(|byte| ROOM_CODE_ALPHABET.as_bytes().contains(byte));
        if !valid_suffix {
            return Err(ProtocolError::InvalidRoomCode(raw.to_owned()));
        }
        Ok(Self(normalized))
    }

    /// Creates a validated [`RoomCode`] from any string reference.
    pub fn new(raw: impl AsRef<str>) -> Result<Self, ProtocolError> {
        Self::parse(raw.as_ref())
    }

    /// Returns the canonical `OKY-XXXX` room code string.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns the 4-character alphanumeric suffix after `OKY-`.
    pub fn suffix(&self) -> &str {
        &self.0[ROOM_CODE_PREFIX.len()..]
    }
}

impl AsRef<str> for RoomCode {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for RoomCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for RoomCode {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl TryFrom<String> for RoomCode {
    type Error = ProtocolError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

impl From<RoomCode> for String {
    fn from(value: RoomCode) -> Self {
        value.0
    }
}

/// Opaque bearer token authenticating an active player session.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct SessionToken(String);

impl SessionToken {
    /// Creates a validated [`SessionToken`].
    pub fn new(token: impl Into<String>) -> Result<Self, ProtocolError> {
        validate_non_empty_id("session_token", token.into()).map(Self)
    }

    /// Returns the raw session token slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for SessionToken {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for SessionToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for SessionToken {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

impl TryFrom<String> for SessionToken {
    type Error = ProtocolError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<SessionToken> for String {
    fn from(value: SessionToken) -> Self {
        value.0
    }
}

/// Server-assigned stable identifier for a registered player account.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct AccountId(String);

impl AccountId {
    /// Creates a validated [`AccountId`].
    pub fn new(id: impl Into<String>) -> Result<Self, ProtocolError> {
        validate_non_empty_id("account_id", id.into()).map(Self)
    }

    /// Returns the account identifier as a string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for AccountId {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for AccountId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for AccountId {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

impl TryFrom<String> for AccountId {
    type Error = ProtocolError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<AccountId> for String {
    fn from(value: AccountId) -> Self {
        value.0
    }
}

/// Scoped single-table token allowing a disconnected player to reclaim their seat.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ReconnectToken(String);

impl ReconnectToken {
    /// Creates a validated [`ReconnectToken`].
    pub fn new(token: impl Into<String>) -> Result<Self, ProtocolError> {
        validate_non_empty_id("reconnect_token", token.into()).map(Self)
    }

    /// Returns the raw reconnect token slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for ReconnectToken {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for ReconnectToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for ReconnectToken {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

impl TryFrom<String> for ReconnectToken {
    type Error = ProtocolError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<ReconnectToken> for String {
    fn from(value: ReconnectToken) -> Self {
        value.0
    }
}

/// Trait implemented by versioned wire envelopes so [`decode_json`] can enforce
/// [`PROTOCOL_VERSION`] compatibility consistently.
pub trait VersionedEnvelope: Sized {
    /// Returns the protocol version carried by this envelope.
    fn protocol_version(&self) -> u16;

    /// Validates that [`Self::protocol_version`] matches [`PROTOCOL_VERSION`].
    fn validate_version(&self) -> Result<(), ProtocolError> {
        let received = self.protocol_version();
        if received != PROTOCOL_VERSION {
            return Err(ProtocolError::UnsupportedProtocolVersion {
                expected: PROTOCOL_VERSION,
                received,
            });
        }
        Ok(())
    }
}

/// Versioned top-level envelope for every message sent from a client to the server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientEnvelope {
    /// Wire protocol version (must equal [`PROTOCOL_VERSION`]).
    pub protocol_version: u16,
    /// Optional client-assigned request correlation ID echoed back by the server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_id: Option<RequestId>,
    /// Client message payload.
    pub message: ClientMessage,
}

impl ClientEnvelope {
    /// Creates a new [`ClientEnvelope`] stamped with [`PROTOCOL_VERSION`] and no `request_id`.
    pub fn new(message: impl Into<ClientMessage>) -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION,
            request_id: None,
            message: message.into(),
        }
    }

    /// Creates a new [`ClientEnvelope`] stamped with [`PROTOCOL_VERSION`] and a [`RequestId`].
    pub fn with_request_id(request_id: RequestId, message: impl Into<ClientMessage>) -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION,
            request_id: Some(request_id),
            message: message.into(),
        }
    }

    /// Encodes this envelope into a compact JSON string.
    pub fn to_json(&self) -> Result<String, ProtocolError> {
        encode_json(self)
    }

    /// Decodes a [`ClientEnvelope`] from JSON and enforces [`PROTOCOL_VERSION`].
    pub fn from_json(json: &str) -> Result<Self, ProtocolError> {
        decode_json(json)
    }
}

impl VersionedEnvelope for ClientEnvelope {
    fn protocol_version(&self) -> u16 {
        self.protocol_version
    }
}

/// Versioned top-level envelope for every message sent from the server to a client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerEnvelope {
    /// Wire protocol version (must equal [`PROTOCOL_VERSION`]).
    pub protocol_version: u16,
    /// Optional [`RequestId`] echoed when replying to a correlated client request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_id: Option<RequestId>,
    /// Server message payload.
    pub message: ServerMessage,
}

impl ServerEnvelope {
    /// Creates an unsolicited server push [`ServerEnvelope`] stamped with [`PROTOCOL_VERSION`].
    pub fn new(message: impl Into<ServerMessage>) -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION,
            request_id: None,
            message: message.into(),
        }
    }

    /// Creates a [`ServerEnvelope`] stamped with [`PROTOCOL_VERSION`] and an optional reply
    /// [`RequestId`].
    pub fn reply(request_id: Option<RequestId>, message: impl Into<ServerMessage>) -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION,
            request_id,
            message: message.into(),
        }
    }

    /// Encodes this envelope into a compact JSON string.
    pub fn to_json(&self) -> Result<String, ProtocolError> {
        encode_json(self)
    }

    /// Decodes a [`ServerEnvelope`] from JSON and enforces [`PROTOCOL_VERSION`].
    pub fn from_json(json: &str) -> Result<Self, ProtocolError> {
        decode_json(json)
    }
}

impl VersionedEnvelope for ServerEnvelope {
    fn protocol_version(&self) -> u16 {
        self.protocol_version
    }
}

#[derive(Deserialize)]
struct VersionHeader {
    protocol_version: u16,
}

/// Serializes any versioned protocol envelope to a compact JSON wire string.
pub fn encode_json<T: Serialize + VersionedEnvelope>(
    envelope: &T,
) -> Result<String, ProtocolError> {
    envelope.validate_version()?;
    Ok(serde_json::to_string(envelope)?)
}

/// Deserializes a versioned protocol envelope from JSON after validating `protocol_version`.
///
/// Inspects the envelope's `protocol_version` header first so incompatible versions always produce
/// [`ProtocolError::UnsupportedProtocolVersion`] even if the inner message schema changed.
pub fn decode_json<T: DeserializeOwned + VersionedEnvelope>(raw: &str) -> Result<T, ProtocolError> {
    let header: VersionHeader = serde_json::from_str(raw)?;
    if header.protocol_version != PROTOCOL_VERSION {
        return Err(ProtocolError::UnsupportedProtocolVersion {
            expected: PROTOCOL_VERSION,
            received: header.protocol_version,
        });
    }
    let envelope: T = serde_json::from_str(raw)?;
    envelope.validate_version()?;
    Ok(envelope)
}
