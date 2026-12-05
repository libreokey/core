//! Integration tests for `libreokey-protocol` wire envelopes, messages, room codes, i18n error
//! codes, quick-chat presets, and Klasik/101 action DTO conversions.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::str::FromStr;

use libreokey_101::{FoldingMode, LayOffPlacement, MeldId, Okey101, Okey101Action, Okey101Config};
use libreokey_achievements::{
    AchievementId, AchievementScope, AchievementTier, AchievementUnlock, RarestBadgeSelection,
    RarityTier, UnlockRate,
};
use libreokey_classic::{ClassicAction, ClassicConfig, ClassicOkey};
use libreokey_core::{OkeyVariant, PlayMode, Seat, SeededRng, TileId, VariantId};
use libreokey_protocol::{
    AccountId, AchievementsUnlocked, Authenticated, ClassicActionPayload, ClientEnvelope,
    ClientMessage, ClientPlatform, CreateTable, DEFAULT_QUICK_CHAT_COOLDOWN_MS, ErrorCode,
    GameActionPayload, HeartbeatPing, HeartbeatPong, Hello, JoinByRoomCode, JoinTable, LeaveTable,
    ListTables, LoginAccount, MatchEventsBroadcast, MatchStateSync, MuteStateUpdated,
    Okey101ActionPayload, PROTOCOL_VERSION, PlayerConnectionChanged, ProtocolError,
    ProtocolErrorPayload, QuickChatBroadcast, QuickChatPhrase, ReconnectTable, ReconnectToken,
    Reconnected, RecoverAccount, RegisterAccount, RegisteredAccount, RequestId, ResumeSession,
    RoomCode, SeatConnectionStatus, SeatOccupancy, SeatOccupant, SendQuickChat, ServerEnvelope,
    ServerHello, ServerMessage, SessionToken, SetSeatMute, StartTableMatch, SubmitAction,
    TableBrowserFilter, TableId, TableJoined, TableKind, TableLeft, TableList, TableRuleConfig,
    TableSnapshot, TableSummary, TableUpdated, decode_json, encode_json,
};
use libreokey_view::{
    ClassicPlayerEvent, FilterPlayerEvent, PlayerEvent, PlayerView, ProjectPlayerView,
    filter_events,
};

fn sample_badge() -> RarestBadgeSelection {
    RarestBadgeSelection {
        achievement_id: AchievementId::OnlineRankedFirstWin,
        badge_icon: Cow::Borrowed("badge_online_ranked_first_win"),
        tier: AchievementTier::Gold,
        rarity: RarityTier::VeryRare,
        unlock_rate: UnlockRate::from_counts(25, 1_000),
    }
}

fn sample_table_snapshot() -> TableSnapshot {
    TableSnapshot {
        table_id: TableId::new("tbl_01JPROTOCOLTEST").expect("valid table id"),
        room_code: Some(RoomCode::parse("oky-7k9m").expect("valid room code")),
        name: "Ankara Akşam Masası".to_owned(),
        kind: TableKind::FriendTable,
        rules: TableRuleConfig::classic(ClassicConfig::partnership()),
        has_password: true,
        in_progress: false,
        host_account_id: AccountId::new("acc_host").expect("valid account id"),
        seats: [
            SeatOccupancy {
                seat: Seat::South,
                occupant: SeatOccupant::Human {
                    account_id: AccountId::new("acc_host").expect("valid account id"),
                    username: "ugur".to_owned(),
                    connected: true,
                    rarest_badge: Some(sample_badge()),
                },
            },
            SeatOccupancy {
                seat: Seat::East,
                occupant: SeatOccupant::Human {
                    account_id: AccountId::new("acc_friend").expect("valid account id"),
                    username: "deniz".to_owned(),
                    connected: true,
                    rarest_badge: None,
                },
            },
            SeatOccupancy {
                seat: Seat::North,
                occupant: SeatOccupant::AiBot {
                    difficulty: "medium".to_owned(),
                    replacing_account_id: None,
                },
            },
            SeatOccupancy {
                seat: Seat::West,
                occupant: SeatOccupant::Empty,
            },
        ],
    }
}

fn assert_client_roundtrip(envelope: ClientEnvelope) {
    let encoded = encode_json(&envelope).expect("client envelope should encode to JSON");
    let decoded: ClientEnvelope =
        decode_json(&encoded).expect("client envelope should decode from JSON");
    assert_eq!(decoded, envelope);
    assert_eq!(
        ClientEnvelope::from_json(&encoded).expect("ClientEnvelope::from_json should succeed"),
        envelope
    );
}

fn assert_server_roundtrip(envelope: ServerEnvelope) {
    let encoded = encode_json(&envelope).expect("server envelope should encode to JSON");
    let decoded: ServerEnvelope =
        decode_json(&encoded).expect("server envelope should decode from JSON");
    assert_eq!(decoded, envelope);
    assert_eq!(
        ServerEnvelope::from_json(&encoded).expect("ServerEnvelope::from_json should succeed"),
        envelope
    );
}

#[test]
fn all_client_messages_roundtrip_json() {
    let table_id = TableId::new("tbl_101").expect("valid table id");
    let room_code = RoomCode::parse("OKY-ABCD").expect("valid room code");
    let session_token = SessionToken::new("sess_token_abc123").expect("valid session token");
    let reconnect_token = ReconnectToken::new("reconn_tok_xyz789").expect("valid reconnect token");

    let messages: Vec<ClientMessage> = vec![
        Hello {
            client_platform: ClientPlatform::Linux,
            client_version: "0.1.0".to_owned(),
            locale: "tr-TR".to_owned(),
            device_fingerprint: "fp_sha256_deadbeef".to_owned(),
        }
        .into(),
        RegisterAccount {
            username: "okey_ustasi".to_owned(),
            password: "correct-horse-battery-staple".to_owned(),
            pow_nonce: 42_1337,
            device_fingerprint: "fp_sha256_deadbeef".to_owned(),
        }
        .into(),
        LoginAccount {
            username: "okey_ustasi".to_owned(),
            password: "correct-horse-battery-staple".to_owned(),
            device_fingerprint: "fp_sha256_deadbeef".to_owned(),
        }
        .into(),
        RecoverAccount {
            username: "okey_ustasi".to_owned(),
            recovery_code: "LOKY-RECOVERY-9988-7766".to_owned(),
            new_password: "new-strong-password".to_owned(),
            device_fingerprint: "fp_sha256_deadbeef".to_owned(),
        }
        .into(),
        ResumeSession {
            session_token,
            device_fingerprint: "fp_sha256_deadbeef".to_owned(),
        }
        .into(),
        ListTables {
            filter: TableBrowserFilter {
                variant_id: Some(VariantId::new(VariantId::OKEY_101).expect("valid variant")),
                play_mode: Some(PlayMode::Partnership),
                kind: Some(TableKind::PublicCasual),
                hide_full: true,
                hide_in_progress: true,
                hide_password_protected: false,
                search_query: Some("katlamalı".to_owned()),
            },
        }
        .into(),
        CreateTable {
            name: "101 Katlamalı Ortili".to_owned(),
            kind: TableKind::FriendTable,
            password: Some("gizli".to_owned()),
            rules: TableRuleConfig::okey101(Okey101Config::partnership(FoldingMode::Folding)),
        }
        .into(),
        JoinTable {
            table_id: table_id.clone(),
            password: Some("gizli".to_owned()),
        }
        .into(),
        JoinByRoomCode {
            room_code,
            password: None,
        }
        .into(),
        LeaveTable {
            table_id: table_id.clone(),
        }
        .into(),
        StartTableMatch {
            table_id: table_id.clone(),
        }
        .into(),
        SubmitAction {
            table_id: table_id.clone(),
            turn_seq: 7,
            action: ClassicAction::Discard(TileId(14)).into(),
        }
        .into(),
        SubmitAction {
            table_id: table_id.clone(),
            turn_seq: 8,
            action: Okey101Action::LayOff {
                tile_id: TileId(55),
                target_meld_id: MeldId(2),
                placement: LayOffPlacement::SwapWildcard,
            }
            .into(),
        }
        .into(),
        ReconnectTable {
            table_id: table_id.clone(),
            reconnect_token,
        }
        .into(),
        SendQuickChat {
            table_id: table_id.clone(),
            phrase: QuickChatPhrase::PartnerNice,
        }
        .into(),
        SetSeatMute {
            table_id,
            target_seat: Seat::West,
            muted: true,
        }
        .into(),
        HeartbeatPing {
            client_time_ms: 1_765_000_123_456,
        }
        .into(),
    ];

    for (idx, msg) in messages.into_iter().enumerate() {
        assert_client_roundtrip(ClientEnvelope::with_request_id(
            RequestId((idx + 1) as u64),
            msg.clone(),
        ));
        assert_client_roundtrip(ClientEnvelope::new(msg));
    }
}

#[test]
fn all_server_messages_roundtrip_json_including_live_player_views_and_events() {
    let table = sample_table_snapshot();
    let table_id = table.table_id.clone();

    // Build real zero-leakage Classic PlayerView & redacted PlayerEvents.
    let mut rng_classic = SeededRng::from_u64(42);
    let classic_start = ClassicOkey
        .start_round(&ClassicConfig::solo(), Seat::South, &mut rng_classic)
        .expect("classic round should start");
    let mut classic_state = classic_start.state;
    let first_tile = classic_state
        .rack(Seat::South)
        .tiles()
        .next()
        .expect("starting seat has tiles")
        .id();
    let mut classic_events = classic_start.events;
    classic_events.extend(
        ClassicOkey
            .apply_action(
                &mut classic_state,
                Seat::South,
                ClassicAction::Discard(first_tile),
            )
            .expect("discard should succeed"),
    );
    classic_events.extend(
        ClassicOkey
            .apply_action(&mut classic_state, Seat::East, ClassicAction::DrawFromStock)
            .expect("stock draw should succeed"),
    );
    let classic_view = PlayerView::from(classic_state.project_view(Seat::South));
    let classic_player_events: Vec<PlayerEvent> = filter_events(&classic_events, Seat::South)
        .into_iter()
        .map(PlayerEvent::from)
        .collect();

    // Verify East's private stock draw was redacted for South before wire transmission.
    assert!(classic_player_events.iter().any(|ev| matches!(
        ev,
        PlayerEvent::Classic(ClassicPlayerEvent::TileDrawnFromStock {
            seat: Seat::East,
            tile: None,
            ..
        })
    )));

    // Build real zero-leakage 101 Okey PlayerView & redacted PlayerEvents.
    let mut rng_101 = SeededRng::from_u64(101);
    let okey101_start = Okey101
        .start_round(
            &Okey101Config::solo(FoldingMode::NonFolding),
            Seat::North,
            &mut rng_101,
        )
        .expect("101 round should start");
    let okey101_view = PlayerView::from(okey101_start.state.project_view(Seat::South));
    let okey101_player_events: Vec<PlayerEvent> = okey101_start
        .events
        .iter()
        .map(|ev| PlayerEvent::from(ev.filter_for_seat(Seat::South)))
        .collect();

    let summary = table.summary();
    assert_eq!(summary.human_count, 2);
    assert_eq!(summary.ai_count, 1);
    assert_eq!(summary.host_username, "ugur");

    let messages: Vec<ServerMessage> = vec![
        ServerHello {
            server_name: "LibreOkey Official TR-1".to_owned(),
            server_version: "0.1.0".to_owned(),
            is_official: true,
            supported_variants: vec![
                VariantId::new(VariantId::CLASSIC).expect("valid classic id"),
                VariantId::new(VariantId::OKEY_101).expect("valid okey101 id"),
            ],
            pow_difficulty: 18,
            inactive_account_ttl_days: 90,
        }
        .into(),
        RegisteredAccount {
            account_id: AccountId::new("acc_new").expect("valid account id"),
            username: "okey_ustasi".to_owned(),
            session_token: SessionToken::new("sess_01").expect("valid session token"),
            recovery_code: "LOKY-REC-1234-5678".to_owned(),
        }
        .into(),
        Authenticated {
            account_id: AccountId::new("acc_host").expect("valid account id"),
            username: "ugur".to_owned(),
            session_token: SessionToken::new("sess_02").expect("valid session token"),
            rarest_badge: Some(sample_badge()),
        }
        .into(),
        TableList {
            tables: vec![TableSummary {
                room_code: Some(RoomCode::parse("OKY-7K9M").expect("valid room code")),
                ..summary
            }],
        }
        .into(),
        TableJoined {
            table: table.clone(),
            your_seat: Seat::South,
            reconnect_token: ReconnectToken::new("rec_tok_01").expect("valid reconnect token"),
        }
        .into(),
        TableUpdated {
            table: table.clone(),
        }
        .into(),
        TableLeft {
            table_id: table_id.clone(),
        }
        .into(),
        MatchStateSync {
            table_id: table_id.clone(),
            turn_seq: 3,
            view: classic_view.clone(),
            active_turn_deadline_ms: Some(1_765_000_030_000),
        }
        .into(),
        MatchStateSync {
            table_id: table_id.clone(),
            turn_seq: 1,
            view: okey101_view,
            active_turn_deadline_ms: None,
        }
        .into(),
        MatchEventsBroadcast {
            table_id: table_id.clone(),
            turn_seq: 3,
            events: classic_player_events,
        }
        .into(),
        MatchEventsBroadcast {
            table_id: table_id.clone(),
            turn_seq: 1,
            events: okey101_player_events,
        }
        .into(),
        Reconnected {
            table,
            your_seat: Seat::South,
            turn_seq: 3,
            view: classic_view,
            active_turn_deadline_ms: Some(1_765_000_030_000),
        }
        .into(),
        PlayerConnectionChanged {
            table_id: table_id.clone(),
            seat: Seat::East,
            status: SeatConnectionStatus::Connected,
        }
        .into(),
        PlayerConnectionChanged {
            table_id: table_id.clone(),
            seat: Seat::East,
            status: SeatConnectionStatus::DisconnectedGrace {
                grace_ends_ms: 1_765_000_090_000,
            },
        }
        .into(),
        PlayerConnectionChanged {
            table_id: table_id.clone(),
            seat: Seat::East,
            status: SeatConnectionStatus::AiTakeover {
                ai_difficulty: "medium".to_owned(),
            },
        }
        .into(),
        PlayerConnectionChanged {
            table_id: table_id.clone(),
            seat: Seat::East,
            status: SeatConnectionStatus::Reclaimed,
        }
        .into(),
        AchievementsUnlocked {
            table_id: Some(table_id.clone()),
            unlocks: vec![AchievementUnlock {
                id: AchievementId::OnlineRankedFirstWin,
                scope: AchievementScope::OnlineVerified,
                tier: AchievementTier::Gold,
                progress: 1,
                target_progress: 1,
            }],
            updated_rarest_badge: Some(sample_badge()),
        }
        .into(),
        QuickChatBroadcast {
            table_id: table_id.clone(),
            from_seat: Seat::East,
            from_username: "deniz".to_owned(),
            phrase: QuickChatPhrase::WellPlayed,
            sent_at_ms: 1_765_000_010_000,
        }
        .into(),
        MuteStateUpdated {
            table_id,
            muted_seats: vec![Seat::West, Seat::North],
        }
        .into(),
        HeartbeatPong {
            client_time_ms: 1_765_000_123_456,
            server_time_ms: 1_765_000_123_498,
        }
        .into(),
        ProtocolErrorPayload::from_code(ErrorCode::UsernameTaken)
            .with_suggestions(["ugur_34", "ugur_okey", "ugur_06"])
            .into(),
        ProtocolErrorPayload::from_code(ErrorCode::ChatCooldownActive)
            .with_retry_after_ms(DEFAULT_QUICK_CHAT_COOLDOWN_MS)
            .into(),
        ProtocolErrorPayload::from_code(ErrorCode::TrainingMatchesRequired)
            .with_detail("remaining_matches", "4")
            .with_detail("required_matches", "10")
            .into(),
        ErrorCode::SameNetworkRankedRestricted.into(),
    ];

    for (idx, msg) in messages.into_iter().enumerate() {
        assert_server_roundtrip(ServerEnvelope::reply(
            Some(RequestId((idx + 1) as u64)),
            msg.clone(),
        ));
        assert_server_roundtrip(ServerEnvelope::new(msg));
    }
}

#[test]
fn room_code_validation_and_normalization() {
    let exact = RoomCode::parse("OKY-ABCD").expect("OKY-ABCD must be valid");
    assert_eq!(exact.as_str(), "OKY-ABCD");
    assert_eq!(exact.suffix(), "ABCD");

    let digits = RoomCode::parse("OKY-7K9M").expect("OKY-7K9M must be valid");
    assert_eq!(digits.as_str(), "OKY-7K9M");

    // Lowercase and surrounding whitespace are normalized to canonical uppercase OKY-XXXX.
    let lower = RoomCode::parse("oky-abcd").expect("lowercase room code should normalize");
    assert_eq!(lower.as_str(), "OKY-ABCD");

    let padded = RoomCode::parse("  oky-2345  ").expect("padded lowercase code should normalize");
    assert_eq!(padded.as_str(), "OKY-2345");

    // Deserializing lowercase JSON normalizes cleanly.
    let from_json: RoomCode =
        serde_json::from_str("\"oky-7k9m\"").expect("JSON room code should normalize");
    assert_eq!(from_json.as_str(), "OKY-7K9M");
    assert_eq!(
        serde_json::to_string(&from_json).expect("serialize room code"),
        "\"OKY-7K9M\""
    );

    // Wrong prefix, wrong length, punctuation, and ambiguous characters (0, O, 1, I, L) must fail.
    let invalid_codes = [
        "",
        "OKY-",
        "OKY-ABC",
        "OKY-ABCDE",
        "ABC-DEFG",
        "OKY_ABCD",
        "OKY-0ABC",
        "OKY-OABC",
        "OKY-1ABC",
        "OKY-IABC",
        "OKY-LABC",
        "OKY-AB-C",
        "OKY-AB C",
        "OKY-ÇDEF",
    ];
    for raw in invalid_codes {
        let err = RoomCode::parse(raw).expect_err(&format!("expected '{raw}' to be rejected"));
        assert!(matches!(err, ProtocolError::InvalidRoomCode(_)));

        let json = serde_json::to_string(raw).expect("encode invalid string");
        assert!(
            serde_json::from_str::<RoomCode>(&json).is_err(),
            "serde must reject invalid room code '{raw}'"
        );
    }
}

#[test]
fn identifier_validation_rejects_empty_and_whitespace() {
    for bad in ["", " ", "has space", "line\nbreak", "\ttab"] {
        assert!(matches!(
            TableId::new(bad),
            Err(ProtocolError::InvalidIdentifier {
                kind: "table_id",
                ..
            })
        ));
        assert!(matches!(
            SessionToken::new(bad),
            Err(ProtocolError::InvalidIdentifier {
                kind: "session_token",
                ..
            })
        ));
        assert!(matches!(
            AccountId::new(bad),
            Err(ProtocolError::InvalidIdentifier {
                kind: "account_id",
                ..
            })
        ));
        assert!(matches!(
            ReconnectToken::new(bad),
            Err(ProtocolError::InvalidIdentifier {
                kind: "reconnect_token",
                ..
            })
        ));
    }
}

#[test]
fn protocol_version_mismatch_is_rejected_on_decode_and_encode() {
    let future_client_json = r#"{
        "protocol_version": 99,
        "request_id": 1,
        "message": { "type": "future_unknown_command", "payload": { "x": 1 } }
    }"#;
    let err = decode_json::<ClientEnvelope>(future_client_json)
        .expect_err("future protocol version must fail");
    assert!(matches!(
        err,
        ProtocolError::UnsupportedProtocolVersion {
            expected: PROTOCOL_VERSION,
            received: 99
        }
    ));

    let zero_server_json = r#"{
        "protocol_version": 0,
        "message": { "type": "heartbeat_pong", "payload": { "client_time_ms": 1, "server_time_ms": 2 } }
    }"#;
    let err = decode_json::<ServerEnvelope>(zero_server_json).expect_err("version 0 must fail");
    assert!(matches!(
        err,
        ProtocolError::UnsupportedProtocolVersion {
            expected: PROTOCOL_VERSION,
            received: 0
        }
    ));

    let mismatched_envelope = ClientEnvelope {
        protocol_version: PROTOCOL_VERSION + 1,
        request_id: None,
        message: HeartbeatPing { client_time_ms: 5 }.into(),
    };
    let err = encode_json(&mismatched_envelope)
        .expect_err("encoding mismatched protocol version must fail");
    assert!(matches!(
        err,
        ProtocolError::UnsupportedProtocolVersion {
            expected: PROTOCOL_VERSION,
            received
        } if received == PROTOCOL_VERSION + 1
    ));
}

#[test]
fn every_error_code_has_unique_keys_non_empty_i18n_and_expected_ranked_copy() {
    let mut wire_codes = BTreeSet::new();
    let mut i18n_keys = BTreeSet::new();

    for code in ErrorCode::ALL {
        let wire = code.as_str();
        let key = code.i18n_key();
        let tr = code.fallback_tr();
        let en = code.fallback_en();

        assert!(!wire.is_empty(), "empty wire code for {code:?}");
        assert!(!key.is_empty(), "empty i18n_key for {code:?}");
        assert!(!tr.trim().is_empty(), "empty fallback_tr for {code:?}");
        assert!(!en.trim().is_empty(), "empty fallback_en for {code:?}");
        assert!(
            wire_codes.insert(wire),
            "duplicate wire code '{wire}' for {code:?}"
        );
        assert!(
            i18n_keys.insert(key),
            "duplicate i18n_key '{key}' for {code:?}"
        );

        let encoded = serde_json::to_string(&code).expect("serialize ErrorCode");
        assert_eq!(encoded, format!("\"{wire}\""));
        let decoded: ErrorCode = serde_json::from_str(&encoded).expect("deserialize ErrorCode");
        assert_eq!(decoded, code);

        let payload = ProtocolErrorPayload::from_code(code);
        assert_eq!(payload.code, code);
        assert_eq!(payload.i18n_key, key);
        assert_eq!(payload.fallback_tr, tr);
        assert_eq!(payload.fallback_en, en);
        assert!(payload.retry_after_ms.is_none());
        assert!(payload.suggestions.is_empty());
        assert!(payload.details.is_empty());
    }

    // Explicitly verify the ranked anti-collusion message cited in libreokey/core#7.
    let same_net = ProtocolErrorPayload::from_code(ErrorCode::SameNetworkRankedRestricted);
    assert_eq!(same_net.i18n_key, "error.ranked.same_network_restricted");
    assert_eq!(
        same_net.fallback_tr,
        "Aynı ağdaki oyuncular sıralamalı masalarda birlikte oynayamaz"
    );
    assert_eq!(
        same_net.fallback_en,
        "Players on the same network cannot play together at ranked tables"
    );
}

#[test]
fn quick_chat_phrases_have_unique_keys_non_empty_translations_and_roundtrip() {
    let mut slugs = BTreeSet::new();
    let mut keys = BTreeSet::new();

    for phrase in QuickChatPhrase::ALL {
        let slug = phrase.as_str();
        let key = phrase.i18n_key();
        let tr = phrase.tr();
        let en = phrase.en();

        assert!(!slug.is_empty());
        assert!(!key.is_empty());
        assert!(!tr.trim().is_empty());
        assert!(!en.trim().is_empty());
        assert!(slugs.insert(slug), "duplicate quick-chat slug '{slug}'");
        assert!(keys.insert(key), "duplicate quick-chat i18n key '{key}'");

        assert_eq!(
            QuickChatPhrase::from_str(slug).expect("parse known quick-chat slug"),
            phrase
        );
        assert_eq!(phrase.to_string(), slug);

        let encoded = serde_json::to_string(&phrase).expect("serialize QuickChatPhrase");
        assert_eq!(encoded, format!("\"{slug}\""));
        let decoded: QuickChatPhrase =
            serde_json::from_str(&encoded).expect("deserialize QuickChatPhrase");
        assert_eq!(decoded, phrase);
    }

    let err = QuickChatPhrase::from_str("toxic_insult").expect_err("unknown phrase must fail");
    assert!(matches!(err, ProtocolError::UnknownQuickChatPhrase(_)));
}

#[test]
fn game_action_payload_converts_and_roundtrips_all_classic_and_101_actions() {
    let classic_actions = [
        ClassicAction::DeclareIndicator,
        ClassicAction::DrawFromStock,
        ClassicAction::DrawFromDiscard,
        ClassicAction::Discard(TileId(7)),
        ClassicAction::FinishRound {
            discard_tile: TileId(105),
        },
    ];

    for action in classic_actions {
        let payload = GameActionPayload::from(action);
        assert_eq!(payload.variant_id(), VariantId::CLASSIC);

        let json = serde_json::to_string(&payload).expect("serialize Classic GameActionPayload");
        let decoded: GameActionPayload =
            serde_json::from_str(&json).expect("deserialize Classic GameActionPayload");
        assert_eq!(decoded, payload);

        let roundtripped = ClassicAction::try_from(decoded.clone())
            .expect("convert Classic GameActionPayload back to ClassicAction");
        assert_eq!(roundtripped, action);

        let wrong_variant = Okey101Action::try_from(decoded)
            .expect_err("Classic payload must not convert into Okey101Action");
        assert!(matches!(
            wrong_variant,
            ProtocolError::ActionVariantMismatch {
                expected_variant: VariantId::OKEY_101,
                actual_variant: VariantId::CLASSIC,
            }
        ));
    }

    let okey101_actions = [
        Okey101Action::DrawFromStock,
        Okey101Action::DrawFromDiscard,
        Okey101Action::OpenSeries {
            melds: vec![
                vec![TileId(1), TileId(2), TileId(3)],
                vec![TileId(10), TileId(23), TileId(36)],
            ],
        },
        Okey101Action::OpenPairs {
            pairs: vec![
                [TileId(4), TileId(56)],
                [TileId(5), TileId(57)],
                [TileId(6), TileId(58)],
                [TileId(7), TileId(59)],
                [TileId(8), TileId(60)],
            ],
        },
        Okey101Action::LayOff {
            tile_id: TileId(12),
            target_meld_id: MeldId(1),
            placement: LayOffPlacement::ExtendRunHigh,
        },
        Okey101Action::Discard(TileId(99)),
    ];

    for action in okey101_actions {
        let payload = GameActionPayload::from(action.clone());
        assert_eq!(payload.variant_id(), VariantId::OKEY_101);

        let json = serde_json::to_string(&payload).expect("serialize 101 GameActionPayload");
        let decoded: GameActionPayload =
            serde_json::from_str(&json).expect("deserialize 101 GameActionPayload");
        assert_eq!(decoded, payload);

        let roundtripped = Okey101Action::try_from(decoded.clone())
            .expect("convert 101 GameActionPayload back to Okey101Action");
        assert_eq!(roundtripped, action);

        let wrong_variant = ClassicAction::try_from(decoded)
            .expect_err("101 payload must not convert into ClassicAction");
        assert!(matches!(
            wrong_variant,
            ProtocolError::ActionVariantMismatch {
                expected_variant: VariantId::CLASSIC,
                actual_variant: VariantId::OKEY_101,
            }
        ));
    }

    // Verify direct ClassicActionPayload / Okey101ActionPayload constructors also roundtrip cleanly.
    let direct_classic = ClassicActionPayload::Discard {
        tile_id: TileId(42),
    };
    assert_eq!(
        ClassicAction::from(direct_classic),
        ClassicAction::Discard(TileId(42))
    );

    let direct_101 = Okey101ActionPayload::Discard {
        tile_id: TileId(43),
    };
    assert_eq!(
        Okey101Action::from(direct_101),
        Okey101Action::Discard(TileId(43))
    );
}
