//! EZY-01..04: the Easy view, a plain list of sections and tiles a volunteer uses instead of the
//! console. It names playbacks; it holds no lighting logic (`specs/modules/easy.md`).

use serde::{Deserialize, Serialize};

use crate::playback::PlaybackId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TileKind {
    Look,
    List,
    Fader,
    GrandMaster,
    Blackout,
    /// A kind this version does not know; `set_easy` refuses it.
    #[serde(other)]
    Unknown,
}

/// What a button on a list tile does (EZY-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EasyButton {
    Go,
    Back,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tile {
    pub kind: TileKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playback: Option<PlaybackId>,
    /// Percent, 1..=100.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legend: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Section {
    pub name: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub solo: bool,
    pub tiles: Vec<Tile>,
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EasyView {
    #[serde(default)]
    pub sections: Vec<Section>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

impl EasyView {
    pub fn is_empty(&self) -> bool {
        self.sections.is_empty() && self.code.is_none()
    }
}
