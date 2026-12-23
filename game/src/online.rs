//! Client-side online state types and JS/WASM event bridge for hosted play
//! (`arena.makscee.ru`). Completely inactive in offline desktop & single-file previews.
#![allow(dead_code)]
use arena::{
    duel::Unit,
    run::{Fight, ResultKind, Run},
    shop::ShopAction,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlinePlayer {
    pub id: String,
    pub username: String,
    #[serde(default)]
    pub is_bot: bool,
    #[serde(default)]
    pub telegram_linked: bool,
    #[serde(default)]
    pub tg_username: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineCrown {
    pub floor: u32,
    pub owner_name: String,
    #[serde(default)]
    pub is_bot: bool,
    #[serde(default)]
    pub defenses: u32,
    #[serde(default)]
    pub claimed_at: Option<i64>,
    pub team: Vec<Unit>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineActivity {
    pub id: i64,
    pub kind: String,
    pub floor: u32,
    pub winner_name: String,
    #[serde(default)]
    pub loser_name: Option<String>,
    #[serde(default)]
    pub battle_id: Option<String>,
    #[serde(default)]
    pub created_at: i64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineTower {
    pub height: u32,
    pub crown: OnlineCrown,
    #[serde(default)]
    pub activity: Vec<OnlineActivity>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineBattle {
    pub id: String,
    pub floor: u32,
    pub fight_kind: Fight,
    pub left_name: String,
    pub right_name: String,
    pub left_team: Vec<Unit>,
    pub right_team: Vec<Unit>,
    pub seed: u32,
    pub outcome: ResultKind,
    #[serde(default)]
    pub turns: u32,
    #[serde(default)]
    pub created_at: i64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineLastFight {
    pub kind: Fight,
    pub outcome: ResultKind,
    pub floor: u32,
    pub battle_id: String,
    pub opponent_name: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineRunSnapshot {
    pub id: String,
    #[serde(default)]
    pub revision: u64,
    #[serde(default)]
    pub over: bool,
    pub run: Run,
    pub tower_height: u32,
    pub has_boss: bool,
    #[serde(default)]
    pub pending_battle: Option<OnlineBattle>,
    #[serde(default)]
    pub last_fight: Option<OnlineLastFight>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineSyncPayload {
    #[serde(default)]
    pub player: Option<OnlinePlayer>,
    #[serde(default)]
    pub run: Option<OnlineRunSnapshot>,
    #[serde(default)]
    pub tower: Option<OnlineTower>,
    #[serde(default)]
    pub dev_mode: bool,
}

#[derive(Clone, Debug, Default)]
pub struct OnlineContext {
    pub player: Option<OnlinePlayer>,
    pub tower: Option<OnlineTower>,
    pub has_boss: bool,
    pub dev_mode: bool,
    pub pending_battle: Option<OnlineBattle>,
    pub replay_battle: Option<OnlineBattle>,
    pub last_battle_id: Option<String>,
    pub last_opponent: Option<String>,
    pub pending_inspect_team: Option<usize>,
    pub busy: bool,
}

#[cfg(target_arch = "wasm32")]
mod js_bridge {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_name = arenaOnlineDispatch)]
        fn arena_online_dispatch(json: &str);
    }

    pub fn emit(json: &str) {
        arena_online_dispatch(json);
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod js_bridge {
    pub fn emit(_json: &str) {}
}

pub fn emit_shop_action(action: &ShopAction) {
    let payload = serde_json::json!({
        "type": "shop_action",
        "action": action,
    });
    js_bridge::emit(&payload.to_string());
}

pub fn emit_battle(kind: Fight) {
    let payload = serde_json::json!({
        "type": "battle",
        "kind": kind,
    });
    js_bridge::emit(&payload.to_string());
}

pub fn emit_settle() {
    js_bridge::emit(r#"{"type":"settle"}"#);
}

pub fn emit_new_run() {
    js_bridge::emit(r#"{"type":"new_run"}"#);
}

pub fn emit_open_account() {
    js_bridge::emit(r#"{"type":"open_account"}"#);
}

pub fn emit_copy_replay(battle_id: &str) {
    let payload = serde_json::json!({
        "type": "copy_replay",
        "battleId": battle_id,
    });
    js_bridge::emit(&payload.to_string());
}

pub fn emit_open_replay(battle_id: &str) {
    let payload = serde_json::json!({
        "type": "open_replay",
        "battleId": battle_id,
    });
    js_bridge::emit(&payload.to_string());
}

pub fn emit_exit_replay() {
    js_bridge::emit(r#"{"type":"exit_replay"}"#);
}
