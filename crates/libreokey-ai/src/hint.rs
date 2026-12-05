//! 'İpucu Al' (Get Hint) API providing tactical move recommendations with structured,
//! i18n-friendly reasons and bilingual (English & Turkish) explanations.
//!
//! All hint functions accept strictly viewer-scoped snapshots ([`ClassicPlayerView`],
//! [`Okey101PlayerView`], or [`PlayerView`]) and evaluate moves using [`AiDifficulty::Hard`]
//! heuristics so players receive strong, zero-information-leakage advice.

use libreokey_101::{LayOffPlacement, MeldId, Okey101Action};
use libreokey_classic::{ClassicAction, FinishKind as ClassicFinishKind};
use libreokey_core::{GameRng, Tile, TileColor, TileId};
use libreokey_view::{ClassicPlayerView, Okey101PlayerView, PlayerView};
use serde::{Deserialize, Serialize};

use crate::classic::decide_classic;
use crate::okey101::decide_okey101;
use crate::{AiDifficulty, AiError, SuggestedAction};

/// Structured, localization-friendly explanation for a recommended move.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HintReason {
    /// Immediately wins a Klasik Okey round by discarding the 15th tile.
    FinishRound {
        /// Whether the winning 14-tile hand is Standard or Çifte (Pairs).
        finish_kind: ClassicFinishKind,
        /// `true` if the discarded 15th tile is a real Okey wildcard (`2x` multiplier).
        discarded_okey: bool,
        /// Physical tile discarded to finish the round.
        discard_tile: TileId,
    },
    /// Declares gösterge by revealing the matching copy of the round indicator.
    DeclareIndicator,
    /// Draws the top discard tile because it immediately completes a winning Klasik Okey hand.
    DrawDiscardToWin {
        /// Top discard tile that completes the winning hand.
        tile: Tile,
    },
    /// Draws the top discard tile because it meaningfully improves hand structure or enables a 101 play.
    DrawDiscardImprovesHand {
        /// Top discard tile being drawn.
        tile: Tile,
    },
    /// Draws from the closed center stock because taking the visible discard is not worthwhile.
    DrawStockSafe,
    /// Opens runs/sets onto the table in 101 Okey (initial opening or follow-up melds).
    OpenSeriesThresholdMet {
        /// Sum of point values of the opened melds.
        points: u16,
        /// Number of melds placed onto the table.
        meld_count: usize,
        /// `true` if this action is the player's initial opening.
        is_initial_open: bool,
    },
    /// Opens pairs (`çift`) onto the table in 101 Okey (initial opening or follow-up pairs).
    OpenPairsThresholdMet {
        /// Number of pairs placed onto the table.
        pair_count: usize,
        /// `true` if this action is the player's initial opening.
        is_initial_open: bool,
    },
    /// Lays off (`işleme`) a playable tile onto an opened 101 table meld.
    LayOffPlayableTile {
        /// Tile placed onto the table meld.
        tile_id: TileId,
        /// Target table meld identifier.
        meld_id: MeldId,
        /// Placement mode on the target meld.
        placement: LayOffPlacement,
    },
    /// Swaps a concrete tile for a real Okey wildcard on a 101 table meld (`Okey Çalma`).
    SwapTableWildcard {
        /// Concrete tile replacing the table wildcard.
        tile_id: TileId,
        /// Target table meld identifier holding the wildcard.
        meld_id: MeldId,
    },
    /// Discards the final tile in 101 Okey to win the round immediately.
    FinishOkey101 {
        /// Final tile discarded to win.
        tile_id: TileId,
        /// `true` if the winning discard is a real Okey wildcard (`2x` bonus).
        discarded_okey: bool,
    },
    /// Discards a high-deadwood / low-synergy tile to maximize remaining meld potential.
    DiscardHighDeadwood {
        /// Tile chosen for discard.
        tile_id: TileId,
    },
    /// Discards a defensively safe tile to avoid feeding the next opponent.
    DiscardSafeDefensive {
        /// Safe tile chosen for discard.
        tile_id: TileId,
    },
    /// Discards a safe tile in 101 Okey to avoid `+101` foul penalties on risky (`işler taş` / Okey) tiles.
    AvoidIslerTasPenalty {
        /// Safe tile chosen for discard.
        tile_id: TileId,
        /// Number of risky tiles (`işler taş` or non-winning Okeys) avoided on the rack.
        avoided_count: usize,
    },
}

impl HintReason {
    /// Returns the stable localization key (`i18n`) corresponding to this hint reason.
    pub const fn key(&self) -> &'static str {
        match self {
            Self::FinishRound { .. } => "hint.classic.finish_round",
            Self::DeclareIndicator => "hint.classic.declare_indicator",
            Self::DrawDiscardToWin { .. } => "hint.classic.draw_discard_to_win",
            Self::DrawDiscardImprovesHand { .. } => "hint.draw_discard_improves_hand",
            Self::DrawStockSafe => "hint.draw_stock_safe",
            Self::OpenSeriesThresholdMet { .. } => "hint.okey101.open_series",
            Self::OpenPairsThresholdMet { .. } => "hint.okey101.open_pairs",
            Self::LayOffPlayableTile { .. } => "hint.okey101.lay_off_tile",
            Self::SwapTableWildcard { .. } => "hint.okey101.swap_wildcard",
            Self::FinishOkey101 { .. } => "hint.okey101.finish_round",
            Self::DiscardHighDeadwood { .. } => "hint.discard_deadwood",
            Self::DiscardSafeDefensive { .. } => "hint.discard_safe_defensive",
            Self::AvoidIslerTasPenalty { .. } => "hint.okey101.avoid_isler_tas_penalty",
        }
    }

    /// Generates concise `(summary_en, summary_tr)` human-readable explanations for this reason.
    pub fn summaries(&self) -> (String, String) {
        match self {
            Self::FinishRound {
                finish_kind,
                discarded_okey,
                discard_tile,
            } => match (finish_kind, discarded_okey) {
                (ClassicFinishKind::Pairs, true) => (
                    format!(
                        "Finish immediately with Çifte (7 pairs) and an Okey discard ({discard_tile}) for a 4x win!"
                    ),
                    format!(
                        "Çifte ve Okey atarak ({discard_tile}) 4x puanla hemen bit!"
                    ),
                ),
                (ClassicFinishKind::Pairs, false) => (
                    format!(
                        "Finish immediately with Çifte (7 pairs) by discarding {discard_tile} for a 2x win."
                    ),
                    format!(
                        "{discard_tile} taşını atarak Çifte ile 2x puanla hemen bit."
                    ),
                ),
                (ClassicFinishKind::Standard, true) => (
                    format!(
                        "Finish immediately by discarding your real Okey ({discard_tile}) for a 2x bonus."
                    ),
                    format!(
                        "Okey ({discard_tile}) atarak 2x puanla hemen bit."
                    ),
                ),
                (ClassicFinishKind::Standard, false) => (
                    format!(
                        "Your 14-tile hand is complete — discard {discard_tile} to win the round."
                    ),
                    format!(
                        "14 taşlık elin hazır — {discard_tile} taşını atarak eli kazan."
                    ),
                ),
            },
            Self::DeclareIndicator => (
                "Declare gösterge now to deduct 1 point from opponents before your first discard."
                    .to_owned(),
                "İlk taşını atmadan önce gösterge yap ve rakiplerden 1 puan düş.".to_owned(),
            ),
            Self::DrawDiscardToWin { tile } => (
                format!(
                    "Take {} from the discard pile — it completes a winning hand immediately.",
                    format_tile_en(*tile)
                ),
                format!(
                    "Yandan {} taşını al — bu taş elini hemen bitiriyor.",
                    format_tile_tr(*tile)
                ),
            ),
            Self::DrawDiscardImprovesHand { tile } => (
                format!(
                    "Take {} from the discard pile to strengthen your melds.",
                    format_tile_en(*tile)
                ),
                format!(
                    "Perlerini güçlendirmek için yandan {} taşını al.",
                    format_tile_tr(*tile)
                ),
            ),
            Self::DrawStockSafe => (
                "Draw from the center stock — the visible discard does not justify revealing your plan."
                    .to_owned(),
                "Yerden taş çek — yandaki taş eline yeterince katkı sağlamıyor.".to_owned(),
            ),
            Self::OpenSeriesThresholdMet {
                points,
                meld_count,
                is_initial_open,
            } => {
                if *is_initial_open {
                    (
                        format!(
                            "Open your hand with {meld_count} meld(s) totaling {points} points."
                        ),
                        format!(
                            "Toplam {points} puanlık {meld_count} per ile elini aç."
                        ),
                    )
                } else {
                    (
                        format!(
                            "Place {meld_count} additional meld(s) ({points} points) onto the table."
                        ),
                        format!(
                            "Masaya {points} puanlık {meld_count} yeni per daha indir."
                        ),
                    )
                }
            }
            Self::OpenPairsThresholdMet {
                pair_count,
                is_initial_open,
            } => {
                if *is_initial_open {
                    (
                        format!("Open your hand with {pair_count} pairs (çift)."),
                        format!("{pair_count} çift ile elini aç."),
                    )
                } else {
                    (
                        format!("Place {pair_count} additional pair(s) onto the table."),
                        format!("Masaya {pair_count} yeni çift daha indir."),
                    )
                }
            }
            Self::LayOffPlayableTile {
                tile_id,
                meld_id,
                placement,
            } => (
                format!(
                    "Lay off tile {tile_id} onto table meld {meld_id} ({}) to shed points.",
                    format_placement_en(*placement)
                ),
                format!(
                    "{tile_id} taşını masadaki {meld_id} perine işleyerek ({}) elindeki puanı azalt.",
                    format_placement_tr(*placement)
                ),
            ),
            Self::SwapTableWildcard { tile_id, meld_id } => (
                format!(
                    "Swap tile {tile_id} into table meld {meld_id} to claim the real Okey wildcard!"
                ),
                format!(
                    "{tile_id} taşını {meld_id} perindeki Okey ile değiştirerek Okey'i eline al!"
                ),
            ),
            Self::FinishOkey101 {
                tile_id,
                discarded_okey,
            } => {
                if *discarded_okey {
                    (
                        format!(
                            "Discard your final real Okey ({tile_id}) to win the round with a 2x bonus!"
                        ),
                        format!(
                            "Son taşın olan Okey'i ({tile_id}) atarak 2x bonusla eli kazan!"
                        ),
                    )
                } else {
                    (
                        format!("Discard your final tile ({tile_id}) to win the round."),
                        format!("Son taşın ({tile_id}) ile yere atıp eli kazan."),
                    )
                }
            }
            Self::DiscardHighDeadwood { tile_id } => (
                format!(
                    "Discard {tile_id} — it contributes the least to your melds and live outs."
                ),
                format!(
                    "{tile_id} taşını at — perlerine ve canlı ihtimallere en az katkı sağlayan taş."
                ),
            ),
            Self::DiscardSafeDefensive { tile_id } => (
                format!(
                    "Discard {tile_id} — it is a defensively safe tile unlikely to help the next player."
                ),
                format!(
                    "{tile_id} taşını at — sağındaki oyuncuya işleme ihtimali düşük güvenli bir taş."
                ),
            ),
            Self::AvoidIslerTasPenalty {
                tile_id,
                avoided_count,
            } => (
                format!(
                    "Discard safe tile {tile_id} to avoid a +101 penalty ({avoided_count} risky tile(s) protected)."
                ),
                format!(
                    "+101 ceza yememek için güvenli {tile_id} taşını at ({avoided_count} işler/Okey taş korundu)."
                ),
            ),
        }
    }
}

#[derive(Debug, Deserialize)]
struct RawMoveHint<A> {
    action: A,
    reason: HintReason,
    reason_key: String,
    summary_en: String,
    summary_tr: String,
    confidence: u8,
}

/// Recommended move with structured rationale, localization key, bilingual summaries, and confidence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MoveHint<A> {
    /// Recommended legal action computed using [`AiDifficulty::Hard`] evaluation.
    pub action: A,
    /// Structured, i18n-friendly tactical reason with typed fields.
    pub reason: HintReason,
    /// Stable localization key (e.g. `"hint.classic.finish_round"`, `"hint.okey101.lay_off_tile"`).
    pub reason_key: &'static str,
    /// Concise human-readable English explanation.
    pub summary_en: String,
    /// Concise human-readable Turkish explanation.
    pub summary_tr: String,
    /// Confidence score in `0..=100`.
    pub confidence: u8,
}

impl<A> MoveHint<A> {
    /// Constructs a [`MoveHint`] from an action, structured [`HintReason`], and confidence (`0..=100`).
    pub(crate) fn new(action: A, reason: HintReason, confidence: u8) -> Self {
        let reason_key = reason.key();
        let (summary_en, summary_tr) = reason.summaries();
        Self {
            action,
            reason,
            reason_key,
            summary_en,
            summary_tr,
            confidence: confidence.min(100),
        }
    }

    /// Maps the wrapped action type while preserving all hint metadata.
    pub fn map_action<B>(self, f: impl FnOnce(A) -> B) -> MoveHint<B> {
        MoveHint {
            action: f(self.action),
            reason: self.reason,
            reason_key: self.reason_key,
            summary_en: self.summary_en,
            summary_tr: self.summary_tr,
            confidence: self.confidence,
        }
    }
}

impl<'de, A: Deserialize<'de>> Deserialize<'de> for MoveHint<A> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = RawMoveHint::<A>::deserialize(deserializer)?;
        Self::try_from(raw).map_err(serde::de::Error::custom)
    }
}

impl<A> TryFrom<RawMoveHint<A>> for MoveHint<A> {
    type Error = String;

    fn try_from(raw: RawMoveHint<A>) -> Result<Self, Self::Error> {
        let expected_key = raw.reason.key();
        if raw.reason_key != expected_key {
            return Err(format!(
                "reason_key mismatch: expected '{expected_key}', got '{}'",
                raw.reason_key
            ));
        }
        if raw.confidence > 100 {
            return Err(format!(
                "invalid hint confidence {}: expected 0..=100",
                raw.confidence
            ));
        }
        Ok(Self {
            action: raw.action,
            reason: raw.reason,
            reason_key: expected_key,
            summary_en: raw.summary_en,
            summary_tr: raw.summary_tr,
            confidence: raw.confidence,
        })
    }
}

/// Suggests a strong tactical move with structured rationale for a Klasik Okey [`ClassicPlayerView`].
///
/// Always uses [`AiDifficulty::Hard`] evaluation strictly from viewer-visible information.
pub fn suggest_classic_hint(
    view: &ClassicPlayerView,
    rng: &mut impl GameRng,
) -> Result<MoveHint<ClassicAction>, AiError> {
    let decision = decide_classic(view, AiDifficulty::Hard, rng)?;
    Ok(MoveHint::new(
        decision.action,
        decision.reason,
        decision.confidence,
    ))
}

/// Suggests a strong tactical move with structured rationale for a 101 Okey [`Okey101PlayerView`].
///
/// Always uses [`AiDifficulty::Hard`] evaluation strictly from viewer-visible information.
pub fn suggest_okey101_hint(
    view: &Okey101PlayerView,
    rng: &mut impl GameRng,
) -> Result<MoveHint<Okey101Action>, AiError> {
    let decision = decide_okey101(view, AiDifficulty::Hard, rng)?;
    Ok(MoveHint::new(
        decision.action,
        decision.reason,
        decision.confidence,
    ))
}

/// Polymorphic 'İpucu Al' entrypoint dispatching across Klasik Okey and 101 Okey [`PlayerView`]s.
pub fn suggest_hint(
    view: &PlayerView,
    rng: &mut impl GameRng,
) -> Result<MoveHint<SuggestedAction>, AiError> {
    match view {
        PlayerView::Classic(classic_view) => {
            Ok(suggest_classic_hint(classic_view, rng)?.map_action(SuggestedAction::Classic))
        }
        PlayerView::Okey101(okey101_view) => {
            Ok(suggest_okey101_hint(okey101_view, rng)?.map_action(SuggestedAction::Okey101))
        }
    }
}

fn format_tile_en(tile: Tile) -> String {
    match tile.face() {
        Some(face) => format!("{} {}", face.color, face.number),
        None => "False Okey".to_owned(),
    }
}

fn format_tile_tr(tile: Tile) -> String {
    match tile.face() {
        Some(face) => {
            let color_tr = match face.color {
                TileColor::Red => "Kırmızı",
                TileColor::Yellow => "Sarı",
                TileColor::Blue => "Mavi",
                TileColor::Black => "Siyah",
            };
            format!("{color_tr} {}", face.number)
        }
        None => "Sahte Okey".to_owned(),
    }
}

const fn format_placement_en(placement: LayOffPlacement) -> &'static str {
    match placement {
        LayOffPlacement::ExtendRunLow => "extend run low",
        LayOffPlacement::ExtendRunHigh => "extend run high",
        LayOffPlacement::ExtendSet => "extend set",
        LayOffPlacement::SwapWildcard => "swap wildcard",
    }
}

const fn format_placement_tr(placement: LayOffPlacement) -> &'static str {
    match placement {
        LayOffPlacement::ExtendRunLow => "serinin başına",
        LayOffPlacement::ExtendRunHigh => "serinin sonuna",
        LayOffPlacement::ExtendSet => "pere ekle",
        LayOffPlacement::SwapWildcard => "Okey değişimi",
    }
}
