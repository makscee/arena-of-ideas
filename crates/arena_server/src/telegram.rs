//! Bilingual RU/EN deep-link Telegram authentication via `@arenaofideas_bot`.
//! Browser starts a 10-minute one-time code, opens `t.me/<bot>?start=<code>`;
//! the bot asks `[Yes] [No]` in Telegram so a shared link can never log in
//! unasked; browser polls for the single-use session token.
use crate::db::{Db, DbError, sanitize_telegram_name};
use serde::{Deserialize, Serialize};
use std::{path::Path, sync::Arc, time::Duration};
use tokio::sync::Mutex;

pub const DEFAULT_BOT_USERNAME: &str = "arenaofideas_bot";
const YES_PREFIX: &str = "y:";
const NO_PREFIX: &str = "n:";

pub const REPLY_DONE: &str = "Готово — вернитесь в игру / Done, go back to the game";
pub const REPLY_EXPIRED: &str = "Ссылка устарела или уже использована — начните заново в игре / This link has expired or was used: start again in the game";
pub const REPLY_HELLO: &str = "Откройте игру и нажмите «Войти через Telegram» / Open the game and tap Log in with Telegram";
pub const REPLY_BOT: &str = "Боты не могут войти / Bots can't log in";
pub const REPLY_TAKEN: &str = "Этот аккаунт уже связан с другим Telegram / That account is already linked to another Telegram";
pub const REPLY_TG_ALREADY_LINKED: &str = "Этот Telegram уже связан с другим игроком Arena — выйдите из гостевого режима, чтобы войти в него / This Telegram is already linked to another Arena account — log out of your guest session first to sign in";
pub const REPLY_FAILED: &str = "Не получилось — попробуйте ещё раз / That didn't work: try again";
pub const REPLY_DECLINED: &str = "Отменено — ничего не произошло / Declined: nothing happened";
pub const REPLY_CHANGED: &str = "Что-то изменилось — начните заново в игре / Something changed: start again in the game";
pub const REPLY_NOT_YOURS: &str = "Эта кнопка не для вас / This button isn't yours";

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct TelegramUser {
    pub id: i64,
    #[serde(default)]
    pub is_bot: bool,
    pub first_name: String,
    pub last_name: Option<String>,
    pub username: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct TelegramChat {
    pub id: i64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct TelegramMessage {
    pub message_id: i64,
    pub chat: TelegramChat,
    pub from: Option<TelegramUser>,
    pub text: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct TelegramCallbackQuery {
    pub id: String,
    pub from: TelegramUser,
    pub data: Option<String>,
    pub message: Option<TelegramMessage>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct TelegramUpdate {
    pub update_id: i64,
    pub message: Option<TelegramMessage>,
    pub callback_query: Option<TelegramCallbackQuery>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InlineButton {
    pub text: String,
    pub callback_data: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BotReply {
    pub text: String,
    pub buttons: Vec<InlineButton>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TapReply {
    pub text: String,
    pub edit_message: bool,
}

enum Decision {
    Login { player_id: String },
    Link { player_id: String },
    New,
}

fn decide(
    db: &Db,
    from: &TelegramUser,
    code_row: &crate::db::TelegramCodeRow,
    now: i64,
) -> Result<Result<Decision, &'static str>, DbError> {
    if from.is_bot {
        return Ok(Err(REPLY_BOT));
    }
    if code_row.ready_player_id.is_some() || code_row.declined || code_row.expires_at <= now {
        return Ok(Err(REPLY_EXPIRED));
    }
    let tg_id = from.id.to_string();
    if let Some(ref asked_tg) = code_row.asked_tg_id
        && asked_tg != &tg_id
    {
        return Ok(Err(REPLY_EXPIRED));
    }
    let linked = db.get_player_by_tg_id(&tg_id)?;
    if let Some(ref pid) = code_row.player_id {
        if let Some(existing) = db.get_player(pid)? {
            if existing.telegram_linked {
                return Ok(Err(REPLY_TAKEN));
            }
            if linked.is_some() {
                return Ok(Err(REPLY_TG_ALREADY_LINKED));
            }
            return Ok(Ok(Decision::Link {
                player_id: existing.id,
            }));
        }
        return Ok(Err(REPLY_EXPIRED));
    }
    if let Some(linked) = linked {
        return Ok(Ok(Decision::Login {
            player_id: linked.id,
        }));
    }
    Ok(Ok(Decision::New))
}

fn ask_bilingual(ru: &str, en: &str) -> String {
    format!("{ru}\n\n{en}")
}

/// Handle `/start <code>` sent to the bot. Never logs in immediately — always
/// asks for explicit `[Yes] [No]` confirmation.
pub fn answer_start(db: &mut Db, from: &TelegramUser, code: &str, now: i64) -> BotReply {
    let Ok(Some(row)) = db.get_telegram_code(code) else {
        return BotReply {
            text: REPLY_EXPIRED.into(),
            buttons: vec![],
        };
    };
    let decision = match decide(db, from, &row, now) {
        Ok(Ok(d)) => d,
        Ok(Err(msg)) => {
            if msg == REPLY_TG_ALREADY_LINKED {
                let _ = db.mark_telegram_declined(&row.code_hash);
            }
            return BotReply {
                text: msg.into(),
                buttons: vec![],
            };
        }
        Err(_) => {
            return BotReply {
                text: REPLY_FAILED.into(),
                buttons: vec![],
            };
        }
    };
    let tg_id = from.id.to_string();
    let (kind, target_pid) = match &decision {
        Decision::Login { player_id } => ("login", Some(player_id.as_str())),
        Decision::Link { player_id } => ("link", Some(player_id.as_str())),
        Decision::New => ("new", None),
    };
    if db
        .mark_telegram_asked(&row.code_hash, &tg_id, kind, target_pid)
        .is_err()
    {
        return BotReply {
            text: REPLY_FAILED.into(),
            buttons: vec![],
        };
    }

    let no = InlineButton {
        text: "Нет / No".into(),
        callback_data: format!("{NO_PREFIX}{code}"),
    };
    match decision {
        Decision::Login { player_id } => {
            let name = db
                .get_player(&player_id)
                .ok()
                .flatten()
                .map(|p| p.username)
                .unwrap_or_else(|| "?".into());
            BotReply {
                text: ask_bilingual(
                    &format!(
                        "Войти в Arena of Ideas как {name}? Нажимайте «Да», только если вы сами только что нажали «Войти через Telegram»."
                    ),
                    &format!(
                        "Log in to Arena of Ideas as {name}? Only tap Yes if you just tapped \"Log in with Telegram\" yourself."
                    ),
                ),
                buttons: vec![
                    InlineButton {
                        text: "Да, войти / Yes, log in".into(),
                        callback_data: format!("{YES_PREFIX}{code}"),
                    },
                    no,
                ],
            }
        }
        Decision::Link { player_id } => {
            let name = db
                .get_player(&player_id)
                .ok()
                .flatten()
                .map(|p| p.username)
                .unwrap_or_else(|| "?".into());
            BotReply {
                text: ask_bilingual(
                    &format!(
                        "Связать этот Telegram с игроком Arena {name}? Ваш прогресс и имя сохранятся на всех устройствах."
                    ),
                    &format!(
                        "Link this Telegram to Arena player {name}? Your progress and handle will sync across devices."
                    ),
                ),
                buttons: vec![
                    InlineButton {
                        text: "Да, связать / Yes, link".into(),
                        callback_data: format!("{YES_PREFIX}{code}"),
                    },
                    no,
                ],
            }
        }
        Decision::New => {
            let base = sanitize_telegram_name(
                &from.first_name,
                from.last_name.as_deref(),
                from.username.as_deref(),
            );
            let chosen = db.find_free_username(&base).unwrap_or(base);
            BotReply {
                text: ask_bilingual(
                    &format!("Создать игрока Arena {chosen} для этого Telegram?"),
                    &format!("Create Arena player {chosen} for this Telegram?"),
                ),
                buttons: vec![
                    InlineButton {
                        text: "Да / Yes".into(),
                        callback_data: format!("{YES_PREFIX}{code}"),
                    },
                    no,
                ],
            }
        }
    }
}

/// Handle a tap on `[Yes]` or `[No]` inline confirmation buttons.
pub fn answer_tap(db: &mut Db, from: &TelegramUser, data: &str, now: i64) -> TapReply {
    let (yes, code) = if let Some(rest) = data.strip_prefix(YES_PREFIX) {
        (true, rest)
    } else if let Some(rest) = data.strip_prefix(NO_PREFIX) {
        (false, rest)
    } else {
        return TapReply {
            text: REPLY_EXPIRED.into(),
            edit_message: false,
        };
    };

    let Ok(Some(row)) = db.get_telegram_code(code) else {
        return TapReply {
            text: REPLY_EXPIRED.into(),
            edit_message: true,
        };
    };
    let Some(ref asked_tg) = row.asked_tg_id else {
        return TapReply {
            text: REPLY_EXPIRED.into(),
            edit_message: true,
        };
    };
    let tg_id = from.id.to_string();
    if asked_tg != &tg_id {
        return TapReply {
            text: REPLY_NOT_YOURS.into(),
            edit_message: false,
        };
    }

    let decision = match decide(db, from, &row, now) {
        Ok(Ok(d)) => d,
        Ok(Err(msg)) => {
            return TapReply {
                text: msg.into(),
                edit_message: true,
            };
        }
        Err(_) => {
            return TapReply {
                text: REPLY_FAILED.into(),
                edit_message: true,
            };
        }
    };
    let (kind, target_pid) = match &decision {
        Decision::Login { player_id } => ("login", Some(player_id.as_str())),
        Decision::Link { player_id } => ("link", Some(player_id.as_str())),
        Decision::New => ("new", None),
    };
    if row.asked_kind.as_deref() != Some(kind) || row.asked_player_id.as_deref() != target_pid {
        let _ = db.drop_telegram_code(&row.code_hash);
        return TapReply {
            text: REPLY_CHANGED.into(),
            edit_message: true,
        };
    }
    if !yes {
        let _ = db.mark_telegram_declined(&row.code_hash);
        return TapReply {
            text: REPLY_DECLINED.into(),
            edit_message: true,
        };
    }

    let suggested = sanitize_telegram_name(
        &from.first_name,
        from.last_name.as_deref(),
        from.username.as_deref(),
    );
    match db.finalize_telegram_yes(
        &row.code_hash,
        kind,
        target_pid,
        &tg_id,
        from.username.as_deref(),
        &suggested,
        now,
    ) {
        Ok(_) => TapReply {
            text: REPLY_DONE.into(),
            edit_message: true,
        },
        Err(_) => TapReply {
            text: REPLY_FAILED.into(),
            edit_message: true,
        },
    }
}

pub fn parse_start_code(text: &str) -> Option<Option<&str>> {
    let trimmed = text.trim();
    let mut parts = trimmed.split_whitespace();
    let cmd = parts.next()?;
    let is_start = cmd == "/start" || cmd.starts_with("/start@");
    if !is_start {
        return None;
    }
    Some(parts.next())
}

/// Load Telegram bot token from `ARENA_TELEGRAM_BOT_TOKEN` or an env file
/// pointed to by `ARENA_TELEGRAM_ENV` (supports `TELEGRAM_BOT_TOKEN=...`,
/// `ARENA_TELEGRAM_BOT_TOKEN=...`, or `BOT_TOKEN=...`). Never logs the token.
pub fn load_bot_token() -> Option<String> {
    if let Ok(tok) = std::env::var("ARENA_TELEGRAM_BOT_TOKEN") {
        let t = tok.trim();
        if !t.is_empty() {
            return Some(t.to_owned());
        }
    }
    let env_path = std::env::var("ARENA_TELEGRAM_ENV").ok()?;
    parse_token_from_file(Path::new(&env_path))
}

pub fn parse_token_from_file(path: &Path) -> Option<String> {
    let contents = std::fs::read_to_string(path).ok()?;
    for line in contents.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line).trim();
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            if matches!(
                key,
                "TELEGRAM_BOT_TOKEN" | "ARENA_TELEGRAM_BOT_TOKEN" | "BOT_TOKEN" | "TOKEN"
            ) {
                let val = v.trim().trim_matches('"').trim_matches('\'');
                if !val.is_empty() {
                    return Some(val.to_owned());
                }
            }
        }
    }
    None
}

#[derive(Deserialize)]
struct TgResponse<T> {
    ok: bool,
    result: Option<T>,
}

pub struct HttpTelegramClient {
    client: reqwest::Client,
    token: String,
}

impl HttpTelegramClient {
    pub fn new(token: String) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(35))
            .build()
            .expect("reqwest client");
        Self { client, token }
    }

    fn url(&self, method: &str) -> String {
        format!("https://api.telegram.org/bot{}/{method}", self.token)
    }

    pub async fn get_updates(&self, offset: i64) -> Result<Vec<TelegramUpdate>, String> {
        let resp = self
            .client
            .post(self.url("getUpdates"))
            .json(&serde_json::json!({
                "offset": offset,
                "timeout": 25,
                "allowed_updates": ["message", "callback_query"],
            }))
            .send()
            .await
            .map_err(|_| "telegram getUpdates network error".to_owned())?;
        let parsed: TgResponse<Vec<TelegramUpdate>> = resp
            .json()
            .await
            .map_err(|_| "telegram getUpdates parse error".to_owned())?;
        if !parsed.ok {
            return Err("telegram getUpdates returned ok=false".to_owned());
        }
        Ok(parsed.result.unwrap_or_default())
    }

    pub async fn send_message(
        &self,
        chat_id: i64,
        text: &str,
        buttons: &[InlineButton],
    ) -> Result<(), String> {
        let mut body = serde_json::json!({
            "chat_id": chat_id,
            "text": text,
        });
        if !buttons.is_empty() {
            let row: Vec<serde_json::Value> = buttons
                .iter()
                .map(|b| {
                    serde_json::json!({
                        "text": b.text,
                        "callback_data": b.callback_data,
                    })
                })
                .collect();
            body["reply_markup"] = serde_json::json!({ "inline_keyboard": [row] });
        }
        self.client
            .post(self.url("sendMessage"))
            .json(&body)
            .send()
            .await
            .map_err(|_| "telegram sendMessage error".to_owned())?;
        Ok(())
    }

    pub async fn edit_message_text(
        &self,
        chat_id: i64,
        message_id: i64,
        text: &str,
    ) -> Result<(), String> {
        self.client
            .post(self.url("editMessageText"))
            .json(&serde_json::json!({
                "chat_id": chat_id,
                "message_id": message_id,
                "text": text,
            }))
            .send()
            .await
            .map_err(|_| "telegram editMessageText error".to_owned())?;
        Ok(())
    }

    pub async fn answer_callback_query(&self, id: &str, text: &str) -> Result<(), String> {
        self.client
            .post(self.url("answerCallbackQuery"))
            .json(&serde_json::json!({
                "callback_query_id": id,
                "text": text,
            }))
            .send()
            .await
            .map_err(|_| "telegram answerCallbackQuery error".to_owned())?;
        Ok(())
    }
}

pub async fn run_polling_loop(db: Arc<Mutex<Db>>, token: String) {
    let api = HttpTelegramClient::new(token);
    let mut offset: i64 = 0;
    tracing::info!("Telegram bot long-polling started");
    loop {
        match api.get_updates(offset).await {
            Ok(updates) => {
                for update in updates {
                    offset = offset.max(update.update_id + 1);
                    let now = crate::db::now_unix();
                    if let Some(cb) = update.callback_query {
                        let reply = {
                            let mut guard = db.lock().await;
                            answer_tap(&mut guard, &cb.from, cb.data.as_deref().unwrap_or(""), now)
                        };
                        if reply.edit_message
                            && let Some(msg) = cb.message
                        {
                            let _ = api
                                .edit_message_text(msg.chat.id, msg.message_id, &reply.text)
                                .await;
                        }
                        let _ = api.answer_callback_query(&cb.id, &reply.text).await;
                    } else if let Some(msg) = update.message
                        && let Some(ref text) = msg.text
                        && let Some(start_arg) = parse_start_code(text)
                        && let Some(from) = msg.from
                    {
                        let reply = match start_arg {
                            Some(code) => {
                                let mut guard = db.lock().await;
                                answer_start(&mut guard, &from, code, now)
                            }
                            None => BotReply {
                                text: REPLY_HELLO.into(),
                                buttons: vec![],
                            },
                        };
                        let _ = api
                            .send_message(msg.chat.id, &reply.text, &reply.buttons)
                            .await;
                    }
                }
            }
            Err(err) => {
                tracing::warn!("{err}; retrying in 3s");
                tokio::time::sleep(Duration::from_secs(3)).await;
            }
        }
    }
}
