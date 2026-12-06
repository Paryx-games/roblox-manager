//! Who is inside a private server.
//!
//! Roblox's server list names few of its players and gives an anonymous
//! thumbnail token for the rest. A player is only named when Roblox returns
//! them, or when an account the user can already see reports this exact server.
//! Strangers are never identified by matching their pictures.

use std::collections::{HashMap, HashSet};

use serde::Serialize;
use serde_json::Value;

use crate::{auth::RobloxClient, instances::normalize_job_id, CoreError};

/// Roblox's private servers are far smaller than this; it bounds bad responses.
const MAX_PLAYERS: usize = 100;
const MAX_PAGES: usize = 10;

#[derive(Debug, Default, PartialEq)]
pub struct ListedPlayer {
    pub user_id: Option<u64>,
    pub username: String,
    pub display_name: String,
    pub token: Option<String>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Roster {
    /// Present only while the server is running.
    pub job_id: Option<String>,
    pub playing: usize,
    pub max_players: Option<u64>,
    pub listed: Vec<ListedPlayer>,
    pub tokens: Vec<String>,
}

/// A player RM can legitimately put a name to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Known {
    pub user_id: u64,
    pub username: String,
    pub display_name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerPlayer {
    /// `None` for a player Roblox does not identify.
    pub user_id: Option<u64>,
    pub username: String,
    pub display_name: String,
    pub avatar_url: String,
}

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .chars()
        .take(64)
        .collect()
}

fn token(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|token| {
            !token.is_empty()
                && token.len() <= 128
                && token.bytes().all(|byte| byte.is_ascii_alphanumeric())
        })
        .map(str::to_string)
}

fn rows<'a>(value: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    value
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(MAX_PLAYERS)
}

/// The server with this access code on one page of the list.
fn roster_from_page(body: &Value, access_code: &str) -> Option<Roster> {
    let server = body.get("data")?.as_array()?.iter().find(|server| {
        server
            .get("accessCode")
            .and_then(Value::as_str)
            .is_some_and(|code| code.eq_ignore_ascii_case(access_code))
    })?;
    let listed: Vec<_> = rows(server, "players")
        .map(|player| ListedPlayer {
            user_id: player
                .get("id")
                .and_then(Value::as_u64)
                .filter(|id| *id > 0),
            username: text(player, "name"),
            display_name: text(player, "displayName"),
            token: player.get("playerToken").and_then(token),
        })
        .collect();
    let tokens: Vec<_> = rows(server, "playerTokens").filter_map(token).collect();
    let reported = server
        .get("playing")
        .and_then(Value::as_u64)
        .unwrap_or_default();
    Some(Roster {
        job_id: normalize_job_id(server.get("id").and_then(Value::as_str)),
        playing: usize::try_from(reported)
            .unwrap_or(MAX_PLAYERS)
            .max(tokens.len())
            .max(listed.len())
            .min(MAX_PLAYERS),
        max_players: server.get("maxPlayers").and_then(Value::as_u64),
        listed,
        tokens,
    })
}

/// `None` when this account's list does not include the server, which is not
/// the same as the server being empty.
pub async fn fetch_roster(
    client: &RobloxClient,
    cookie: &str,
    place_id: u64,
    access_code: &str,
) -> Result<Option<Roster>, CoreError> {
    let unreadable = || CoreError::RobloxApi {
        status: 0,
        message: "The private server list could not be read".into(),
    };
    if place_id == 0 || uuid::Uuid::parse_str(access_code).is_err() {
        return Err(unreadable());
    }
    let mut cursor: Option<String> = None;
    let mut seen = HashSet::new();
    for _ in 0..MAX_PAGES {
        let mut url = reqwest::Url::parse(&format!(
            "https://games.roblox.com/v1/games/{place_id}/private-servers"
        ))
        .map_err(|_| unreadable())?;
        if let Some(cursor) = &cursor {
            url.query_pairs_mut()
                .append_pair("exclusiveStartKeyCursor", cursor);
        }
        let body: Value = client.get_json(url.as_str(), cookie).await?;
        if !body.get("data").is_some_and(Value::is_array) {
            return Err(unreadable());
        }
        if let Some(roster) = roster_from_page(&body, access_code) {
            return Ok(Some(roster));
        }
        cursor = body
            .get("nextPageCursor")
            .and_then(Value::as_str)
            .filter(|next| !next.is_empty() && next.len() <= 4096)
            .map(str::to_string);
        match &cursor {
            None => return Ok(None),
            Some(next) if !seen.insert(next.clone()) => return Err(unreadable()),
            Some(_) => {}
        }
    }
    Err(unreadable())
}

fn image_url(value: &str) -> bool {
    reqwest::Url::parse(value).is_ok_and(|url| {
        url.scheme() == "https"
            && url
                .host_str()
                .is_some_and(|host| host.ends_with(".rbxcdn.com"))
    })
}

fn images_by_token(body: &Value) -> HashMap<String, String> {
    rows(body, "data")
        .filter(|entry| entry.get("state").and_then(Value::as_str) == Some("Completed"))
        .filter_map(|entry| {
            let id = entry.get("requestId")?.as_str()?;
            let url = entry.get("imageUrl")?.as_str()?;
            image_url(url).then(|| (id.to_string(), url.to_string()))
        })
        .collect()
}

/// Headshots for anonymous player tokens, at the same size RM asks for known
/// users so one person is not drawn twice.
pub async fn fetch_token_images(
    client: &RobloxClient,
    tokens: &[String],
) -> Result<HashMap<String, String>, CoreError> {
    if tokens.is_empty() {
        return Ok(HashMap::new());
    }
    let body: Value = tokens
        .iter()
        .take(MAX_PLAYERS)
        .map(|token| {
            serde_json::json!({
                "requestId": token,
                "token": token,
                "targetId": 0,
                "type": "AvatarHeadShot",
                "size": "150x150",
                "format": "Png",
                "isCircular": false,
            })
        })
        .collect::<Vec<_>>()
        .into();
    let response: Value = client
        .post_json("https://thumbnails.roblox.com/v1/batch", "", Some(&body))
        .await?;
    Ok(images_by_token(&response))
}

/// Everyone to draw: named players first, then one anonymous head for each
/// remaining place in the count.
pub fn assemble(
    roster: &Roster,
    confirmed: &[Known],
    user_images: &HashMap<u64, String>,
    token_images: &HashMap<String, String>,
) -> Vec<ServerPlayer> {
    let mut seen = HashSet::new();
    let mut used_tokens = HashSet::new();
    let mut players = Vec::new();
    let listed = roster.listed.iter().filter_map(|player| {
        Some((
            player.user_id?,
            &player.username,
            &player.display_name,
            player.token.as_ref(),
        ))
    });
    let confirmed = confirmed.iter().map(|known| {
        (
            known.user_id,
            &known.username,
            &known.display_name,
            None::<&String>,
        )
    });
    for (user_id, username, display_name, token) in listed.chain(confirmed) {
        if !seen.insert(user_id) {
            continue;
        }
        if let Some(token) = token {
            used_tokens.insert(token.as_str());
        }
        let avatar_url = token
            .and_then(|token| token_images.get(token))
            .or_else(|| user_images.get(&user_id))
            .cloned()
            .unwrap_or_default();
        players.push(ServerPlayer {
            user_id: Some(user_id),
            username: username.clone(),
            display_name: display_name.clone(),
            avatar_url,
        });
    }
    let named_images: HashSet<_> = players
        .iter()
        .map(|player| player.avatar_url.clone())
        .filter(|url| !url.is_empty())
        .collect();
    let unnamed = roster.playing.saturating_sub(players.len());
    let mut images = roster
        .tokens
        .iter()
        .filter(|token| !used_tokens.contains(token.as_str()))
        .filter_map(|token| token_images.get(token))
        .filter(|url| !named_images.contains(*url));
    players.extend((0..unnamed).map(|_| ServerPlayer {
        user_id: None,
        username: String::new(),
        display_name: String::new(),
        avatar_url: images.next().cloned().unwrap_or_default(),
    }));
    players
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODE: &str = "00000000-0000-4000-8000-000000000001";
    const JOB: &str = "00000000-0000-4000-8000-000000000002";

    fn page(server: Value) -> Value {
        serde_json::json!({ "data": [{ "accessCode": "other" }, server] })
    }

    #[test]
    fn a_server_is_matched_by_access_code_and_tolerates_missing_fields() {
        let empty = roster_from_page(&page(serde_json::json!({ "accessCode": CODE })), CODE);
        assert_eq!(empty, Some(Roster::default()));
        assert_eq!(roster_from_page(&page(Value::Null), CODE), None);
        assert_eq!(roster_from_page(&serde_json::json!({}), CODE), None);
    }

    #[test]
    fn only_well_formed_players_and_tokens_are_read() {
        let roster = roster_from_page(
            &page(serde_json::json!({
                "accessCode": CODE,
                "id": JOB,
                "playing": 3,
                "maxPlayers": 8,
                "players": [{ "id": 5, "name": "five", "displayName": "Five", "playerToken": "AA" }, { "id": -1 }],
                "playerTokens": ["AA", "BB", "../bad", 4],
            })),
            CODE,
        )
        .unwrap();
        assert_eq!(roster.job_id.as_deref(), Some(JOB));
        assert_eq!(roster.playing, 3);
        assert_eq!(roster.tokens, ["AA", "BB"]);
        assert_eq!(roster.listed[0].user_id, Some(5));
        assert_eq!(roster.listed[1].user_id, None);
    }

    #[test]
    fn only_completed_roblox_images_are_used() {
        let images = images_by_token(&serde_json::json!({ "data": [
            { "requestId": "AA", "state": "Completed", "imageUrl": "https://tr.rbxcdn.com/a.png" },
            { "requestId": "BB", "state": "Pending", "imageUrl": "https://tr.rbxcdn.com/b.png" },
            { "requestId": "CC", "state": "Completed", "imageUrl": "https://example.com/c.png" },
        ] }));
        assert_eq!(images.len(), 1);
        assert!(images.contains_key("AA"));
    }

    #[test]
    fn named_players_are_not_drawn_again_as_strangers() {
        let roster = Roster {
            playing: 4,
            listed: vec![ListedPlayer {
                user_id: Some(5),
                token: Some("AA".into()),
                ..Default::default()
            }],
            tokens: vec!["AA".into(), "BB".into(), "CC".into()],
            ..Default::default()
        };
        let confirmed = [
            Known {
                user_id: 5,
                ..Default::default()
            },
            Known {
                user_id: 6,
                ..Default::default()
            },
        ];
        let user_images = HashMap::from([(6, "six".to_string())]);
        let token_images = HashMap::from([
            ("AA".to_string(), "five".to_string()),
            ("BB".to_string(), "six".to_string()),
            ("CC".to_string(), "stranger".to_string()),
        ]);
        let players = assemble(&roster, &confirmed, &user_images, &token_images);
        let drawn: Vec<_> = players
            .iter()
            .map(|player| (player.user_id, player.avatar_url.as_str()))
            .collect();
        assert_eq!(
            drawn,
            [
                (Some(5), "five"),
                (Some(6), "six"),
                (None, "stranger"),
                (None, "")
            ]
        );
    }

    #[test]
    fn an_empty_server_has_no_heads() {
        assert!(assemble(&Roster::default(), &[], &HashMap::new(), &HashMap::new()).is_empty());
    }
}
