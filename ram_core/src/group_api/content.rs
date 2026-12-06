//! Community announcements and forums, read through a signed-in account.
//!
//! Roblox does not publish these endpoints. The routes and field names follow
//! the ones its own community pages use, so every field is treated as optional
//! and every response as untrusted.

use std::collections::HashMap;

use serde::Serialize;
use serde_json::Value;

use super::value_u64;
use crate::api::trusted_roblox_image_url;
use crate::auth::{RobloxClient, CHALLENGE_MARKER};
use crate::cached_api;
use crate::error::CoreError;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RichKind {
    #[default]
    Group,
    Text,
    Paragraph,
    Heading,
    Quote,
    CodeBlock,
    BulletList,
    OrderedList,
    ListItem,
    Divider,
    Link,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RichNode {
    pub kind: RichKind,
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub code: bool,
    pub url: Option<String>,
    pub children: Vec<RichNode>,
}

/// Formatted blocks when Roblox sends usable rich text, and plain text otherwise.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RichContent {
    pub text: String,
    pub blocks: Vec<RichNode>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentAuthor {
    pub user_id: Option<u64>,
    pub name: String,
    pub verified: bool,
    pub role: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentReaction {
    pub emote_id: String,
    pub name: String,
    pub image_url: Option<String>,
    pub count: u64,
    pub count_visible: bool,
    pub mine: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Announcement {
    pub id: String,
    pub title: String,
    pub content: RichContent,
    pub created: Option<String>,
    pub author: ContentAuthor,
    #[serde(skip)]
    pub image_asset_id: Option<u64>,
    pub has_image: bool,
    pub image_url: Option<String>,
    pub reactions: Vec<ContentReaction>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForumCategory {
    pub id: String,
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForumPost {
    pub id: String,
    pub title: String,
    pub content: RichContent,
    pub created: Option<String>,
    pub author: ContentAuthor,
    pub first_comment_id: Option<String>,
    pub reply_count: Option<u64>,
    pub pinned: bool,
    pub locked: bool,
    #[serde(skip)]
    pub image_asset_ids: Vec<u64>,
    pub image_count: usize,
    pub image_urls: Vec<String>,
    pub reactions: Vec<ContentReaction>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForumComment {
    pub id: String,
    pub content: RichContent,
    pub created: Option<String>,
    pub author: ContentAuthor,
    #[serde(skip)]
    pub image_asset_ids: Vec<u64>,
    pub image_count: usize,
    pub image_urls: Vec<String>,
    pub reactions: Vec<ContentReaction>,
    pub thread_id: Option<String>,
    pub replies: Vec<ForumComment>,
    pub replies_cursor: Option<String>,
    pub has_more_replies: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentPage<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<String>,
    /// Something secondary failed; the items shown are still correct.
    pub warning: Option<String>,
}

/// Emote id to its name and artwork.
type Emotes = HashMap<String, (String, Option<String>)>;

const PAGE_SIZE: &str = "10";
const MAX_RICH_DEPTH: usize = 16;
const MAX_RICH_NODES: usize = 2_000;
const MAX_CATEGORIES: usize = 50;
const MAX_CURSOR: usize = 2_048;

fn invalid() -> CoreError {
    CoreError::RobloxApi {
        status: 200,
        message: "unexpected community response".into(),
    }
}

fn text_of(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

fn id_of(value: &Value, key: &str) -> Option<String> {
    let value = value.get(key)?;
    let id = value
        .as_str()
        .map(str::to_owned)
        .or_else(|| value.as_u64().map(|id| id.to_string()))?;
    valid_forum_id(&id).then_some(id)
}

fn flag(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn slate_document(content: &Value) -> Option<Value> {
    let slate = content.get("slate")?;
    let document = match slate.as_str() {
        Some(text) => serde_json::from_str(text).ok()?,
        None => slate.clone(),
    };
    (document.get("type").and_then(Value::as_str) == Some("document")).then_some(document)
}

fn rich_nodes(nodes: &Value, depth: usize, budget: &mut usize) -> Option<Vec<RichNode>> {
    let Some(nodes) = nodes.as_array() else {
        return Some(Vec::new());
    };
    nodes
        .iter()
        .map(|node| rich_node(node, depth, budget))
        .collect()
}

/// `None` means the document is too large or deep to show faithfully.
fn rich_node(node: &Value, depth: usize, budget: &mut usize) -> Option<RichNode> {
    if depth > MAX_RICH_DEPTH {
        return None;
    }
    *budget = budget.checked_sub(1)?;
    if let Some(text) = node.get("text").and_then(Value::as_str) {
        return Some(RichNode {
            kind: RichKind::Text,
            text: text.to_owned(),
            bold: flag(node, "bold"),
            italic: flag(node, "italic"),
            underline: flag(node, "underline"),
            strike: flag(node, "linethrough"),
            code: flag(node, "codespan"),
            ..RichNode::default()
        });
    }
    let kind = match node.get("type").and_then(Value::as_str).unwrap_or_default() {
        "block-text" | "paragraph" => RichKind::Paragraph,
        kind if kind.starts_with("heading") => RichKind::Heading,
        "blockquote" => RichKind::Quote,
        "code" | "code-block" => RichKind::CodeBlock,
        "unordered-list" => RichKind::BulletList,
        "ordered-list" => RichKind::OrderedList,
        "list-item" => RichKind::ListItem,
        "divider" => RichKind::Divider,
        "link" => RichKind::Link,
        _ => RichKind::Group,
    };
    let url = (kind == RichKind::Link)
        .then(|| node.get("url").and_then(Value::as_str))
        .flatten()
        .and_then(|url| reqwest::Url::parse(url.trim()).ok())
        .filter(|url| matches!(url.scheme(), "http" | "https"))
        .map(|url| url.to_string());
    let label = node
        .get("label")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    Some(RichNode {
        kind,
        text: label,
        url,
        children: match node.get("children") {
            Some(children) => rich_nodes(children, depth + 1, budget)?,
            None => Vec::new(),
        },
        ..RichNode::default()
    })
}

/// `display` is Roblox's translated copy. Blocks and text are taken from one
/// source so a half-translated body never shows the untranslated original.
fn parse_content(content: Option<&Value>, display: Option<&Value>) -> RichContent {
    for source in [display, content].into_iter().flatten() {
        let text = text_of(source, "plainText");
        let blocks = slate_document(source)
            .and_then(|document| {
                rich_nodes(document.get("children")?, 0, &mut MAX_RICH_NODES.clone())
            })
            .unwrap_or_default();
        if !blocks.is_empty() || text.is_some() {
            return RichContent {
                text: text.unwrap_or_default(),
                blocks,
            };
        }
    }
    RichContent::default()
}

fn parse_author(owner: &Value, message: &Value) -> ContentAuthor {
    let info = message
        .get("creatorInfo")
        .or_else(|| owner.get("creatorInfo"));
    ContentAuthor {
        user_id: value_u64(owner, "createdBy").or_else(|| value_u64(message, "createdBy")),
        name: info
            .and_then(|info| text_of(info, "displayName").or_else(|| text_of(info, "username")))
            .unwrap_or_else(|| "Unknown author".into()),
        verified: info.is_some_and(|info| flag(info, "hasVerifiedBadge")),
        role: info.and_then(|info| text_of(info, "groupRoleName")),
        avatar_url: None,
    }
}

fn parse_reactions(value: &Value) -> Vec<ContentReaction> {
    let mut reactions: Vec<_> = value
        .get("reactions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|reaction| {
            let count = value_u64(reaction, "reactionCount")?;
            Some(ContentReaction {
                emote_id: id_of(reaction, "emoteId")?,
                name: "Reaction".into(),
                image_url: None,
                count,
                count_visible: reaction
                    .get("areReactionCountsVisible")
                    .and_then(Value::as_bool)
                    .unwrap_or(true),
                mine: flag(reaction, "hasUserAppliedReaction"),
            })
        })
        .filter(|reaction| reaction.count > 0)
        .collect();
    reactions.sort_by_key(|reaction| std::cmp::Reverse(reaction.count));
    reactions
}

fn attachment_ids(value: &Value) -> Vec<u64> {
    value
        .get("mediaAttachments")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|media| value_u64(media, "assetId"))
        .filter(|id| *id > 0)
        .take(10)
        .collect()
}

/// Entries that cannot be read are dropped, but a page where none can be read
/// is a changed contract and must not look like an empty community.
fn parse_list<T>(value: &Value, parse: impl Fn(&Value) -> Option<T>) -> Result<Vec<T>, CoreError> {
    let data = value
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(invalid)?;
    let items: Vec<T> = data.iter().filter_map(parse).collect();
    if items.is_empty() && !data.is_empty() {
        return Err(invalid());
    }
    Ok(items)
}

fn parse_page<T>(
    value: &Value,
    parse: impl Fn(&Value) -> Option<T>,
) -> Result<ContentPage<T>, CoreError> {
    Ok(ContentPage {
        items: parse_list(value, parse)?,
        next_cursor: text_of(value, "nextPageCursor"),
        warning: None,
    })
}

fn parse_announcement(value: &Value) -> Option<Announcement> {
    let message = value.get("message")?;
    let media = message.get("media");
    let media = media
        .and_then(Value::as_array)
        .and_then(|items| items.first())
        .or(media);
    let image_asset_id = media
        .and_then(|media| value_u64(media, "assetId"))
        .filter(|id| *id > 0);
    Some(Announcement {
        id: id_of(value, "id")?,
        title: text_of(value, "nameToDisplay")
            .or_else(|| text_of(value, "name"))
            .unwrap_or_else(|| "Announcement".into()),
        content: parse_content(message.get("content"), message.get("contentToDisplay")),
        created: text_of(value, "createdAt"),
        author: parse_author(value, message),
        image_asset_id,
        has_image: image_asset_id.is_some(),
        image_url: None,
        reactions: parse_reactions(message),
    })
}

fn parse_announcements(value: &Value) -> Result<ContentPage<Announcement>, CoreError> {
    parse_page(value, parse_announcement)
}

fn parse_post(value: &Value) -> Option<ForumPost> {
    // a post whose opening message is missing still has a title worth showing
    let message = value.get("firstComment").unwrap_or(&Value::Null);
    let image_asset_ids = attachment_ids(message);
    Some(ForumPost {
        id: id_of(value, "id")?,
        title: text_of(value, "nameToDisplay").or_else(|| text_of(value, "name"))?,
        content: parse_content(message.get("content"), message.get("contentToDisplay")),
        created: text_of(value, "createdAt"),
        author: parse_author(value, message),
        first_comment_id: id_of(message, "id"),
        reply_count: value_u64(value, "commentCount").map(|count| count.saturating_sub(1)),
        pinned: flag(value, "isPinned"),
        locked: flag(value, "isLocked"),
        image_count: image_asset_ids.len(),
        image_asset_ids,
        image_urls: Vec::new(),
        reactions: parse_reactions(message),
    })
}

fn parse_posts(value: &Value) -> Result<ContentPage<ForumPost>, CoreError> {
    parse_page(value, parse_post)
}

fn parse_comment(value: &Value, nested: bool) -> Option<ForumComment> {
    let thread = value.get("threadComments").filter(|_| !nested);
    let image_asset_ids = attachment_ids(value);
    Some(ForumComment {
        id: id_of(value, "id")?,
        content: parse_content(value.get("content"), value.get("contentToDisplay")),
        created: text_of(value, "createdAt"),
        author: parse_author(value, value),
        image_count: image_asset_ids.len(),
        image_asset_ids,
        image_urls: Vec::new(),
        reactions: parse_reactions(value),
        thread_id: id_of(value, "threadId"),
        replies: thread
            .and_then(|thread| thread.get("comments")?.as_array())
            .into_iter()
            .flatten()
            .filter_map(|reply| parse_comment(reply, true))
            .collect(),
        replies_cursor: thread.and_then(|thread| text_of(thread, "nextPageCursor")),
        has_more_replies: thread.is_some_and(|thread| flag(thread, "hasMore")),
    })
}

fn parse_comments(value: &Value) -> Result<ContentPage<ForumComment>, CoreError> {
    parse_page(value, |comment| parse_comment(comment, false))
}

fn parse_categories(value: &Value) -> Result<Vec<ForumCategory>, CoreError> {
    let mut ranked = parse_list(value, |category| {
        Some((
            value_u64(category, "rank").unwrap_or(u64::MAX),
            ForumCategory {
                id: id_of(category, "id")?,
                name: text_of(category, "name")?,
                description: text_of(category, "description").unwrap_or_default(),
            },
        ))
    })?;
    ranked.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.name.to_lowercase().cmp(&b.1.name.to_lowercase()))
    });
    Ok(ranked
        .into_iter()
        .take(MAX_CATEGORIES)
        .map(|(_, category)| category)
        .collect())
}

fn reaction_art(name: &str) -> Option<String> {
    let file = match name {
        "love" => "5a1edd5a80c90267f5ffb58f29cc2dc5-reaction_love",
        "angry" => "ddb6500e23b1235aa048d03e8aabeee2-reaction_angry",
        "sad" => "d4bbffc8988163fbf51d6fcbcb39da57-reaction_sad",
        "very-positive" => "65fd29151733879cf19ed3eb56edcd26-reaction_smile",
        "thinking" => "55a78b84c12495198bcbcf0cac3b017a-reaction_thinking",
        "thumbs-up" => "12fa6ee6a029c07f2d5903f71177e151-reaction_thumbs_up",
        "fire" => "31de4960cefa8df1fe8723424ec5cdb8-reaction_fire",
        "skull" => "040c0fbe67952168f4089029cec13e53-reaction_skull",
        "wow" => "6c53bf648f0604857c99c44757717012-reaction_wow",
        _ => return None,
    };
    Some(format!("https://images.rbxcdn.com/{file}.png"))
}

fn parse_emotes(value: &Value) -> Emotes {
    value
        .get("emoteSets")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|set| set.get("emotes")?.as_array())
        .flatten()
        .filter_map(|emote| {
            let name = text_of(emote, "name")?;
            let art = reaction_art(&name);
            Some((id_of(emote, "id")?, (name, art)))
        })
        .collect()
}

/// Forum, post, thread and comment identifiers are placed in URL paths.
pub fn valid_forum_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-')
}

fn group_url(
    group_id: u64,
    segments: &[&str],
    query: &[(&str, &str)],
) -> Result<String, CoreError> {
    if group_id == 0 || !segments.iter().all(|segment| valid_forum_id(segment)) {
        return Err(invalid());
    }
    let mut url =
        reqwest::Url::parse("https://groups.roblox.com/v1/groups").map_err(|_| invalid())?;
    url.path_segments_mut()
        .map_err(|_| invalid())?
        .push(&group_id.to_string())
        .extend(segments);
    if !query.is_empty() {
        url.query_pairs_mut().extend_pairs(query);
    }
    Ok(url.to_string())
}

fn forum_url(group_id: u64, path: &[&str], query: &[(&str, &str)]) -> Result<String, CoreError> {
    let segments: Vec<&str> = std::iter::once("forums")
        .chain(path.iter().copied())
        .collect();
    group_url(group_id, &segments, query)
}

fn paged_query(cursor: Option<&str>) -> Result<Vec<(&'static str, &str)>, CoreError> {
    let mut query = vec![("limit", PAGE_SIZE)];
    if let Some(cursor) = cursor {
        if cursor.is_empty() || cursor.len() > MAX_CURSOR {
            return Err(invalid());
        }
        query.push(("cursor", cursor));
    }
    Ok(query)
}

/// A message for the interface. Roblox response bodies are never repeated.
pub fn describe_error(error: &CoreError) -> String {
    // a bare 403 cannot say whether the login or the access is at fault
    let permission = "Roblox refused this account's request. Its login may have expired, or it may not have permission to view this. Check the account on the Accounts page, then join the community or view as another account.";
    match error {
        CoreError::RateLimited => "Roblox is applying a rate limit. Wait a moment, then try again.",
        CoreError::CookieRejected => permission,
        CoreError::CookieRejectedWithReason(reason) if reason.starts_with(CHALLENGE_MARKER) => {
            "Roblox wants this account to complete a verification challenge. Open the community in the browser, then try again."
        }
        CoreError::CookieRejectedWithReason(_) => permission,
        CoreError::AuthFailed(_) | CoreError::CsrfTokenMissing => {
            "Roblox did not accept this account's session. Check the account, then try again."
        }
        CoreError::RobloxApi { status: 401, .. } => {
            "Roblox says this account needs to sign in again. Reauthenticate it on the Accounts page."
        }
        CoreError::RobloxApi { status: 403, .. } => permission,
        CoreError::RobloxApi { status: 404, .. } => {
            "This content is not available. It may have been removed, or the community has not enabled it."
        }
        CoreError::RobloxApi { status: 200, .. } | CoreError::Json(_) => {
            "Roblox sent an unexpected response. This feature may have changed on Roblox's side."
        }
        CoreError::RobloxApi { .. } => "Roblox had a problem answering. Try again shortly.",
        CoreError::Http(error) if error.is_timeout() => {
            "Roblox took too long to answer. Check your connection, then try again."
        }
        CoreError::Http(_) => "RM could not reach Roblox. Check your connection, then try again.",
        _ => "This content could not be loaded. Try again.",
    }
    .to_string()
}

async fn fetch_value(client: &RobloxClient, url: &str, cookie: &str) -> Result<Value, CoreError> {
    let text = client.get_text(url, cookie).await?;
    serde_json::from_str(&text).map_err(|_| invalid())
}

/// Artwork for asset ids that Roblox has finished rendering.
async fn asset_images(client: &RobloxClient, cookie: &str, ids: &[u64]) -> HashMap<u64, String> {
    let mut images = HashMap::new();
    for chunk in ids.chunks(50) {
        let list = chunk
            .iter()
            .map(u64::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let url = format!(
            "https://thumbnails.roblox.com/v1/assets?assetIds={list}&size=930x480&format=Png"
        );
        let Ok(value) = fetch_value(client, &url, cookie).await else {
            tracing::debug!("Community images could not be resolved");
            continue;
        };
        for entry in value
            .get("data")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if let (Some(id), Some(url)) = (
                value_u64(entry, "targetId"),
                entry
                    .get("imageUrl")
                    .and_then(Value::as_str)
                    .and_then(trusted_roblox_image_url),
            ) {
                images.insert(id, url);
            }
        }
    }
    images
}

async fn avatars(client: &RobloxClient, authors: Vec<&mut ContentAuthor>) {
    let mut ids: Vec<u64> = authors.iter().filter_map(|author| author.user_id).collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        return;
    }
    let Ok(found) = cached_api::fetch_avatars(client, &ids).await else {
        tracing::debug!("Community author avatars could not be resolved");
        return;
    };
    let found: HashMap<_, _> = found.into_iter().collect();
    for author in authors {
        author.avatar_url = author
            .user_id
            .and_then(|id| found.get(&id))
            .and_then(|url| trusted_roblox_image_url(url));
    }
}

async fn emotes(client: &RobloxClient, cookie: &str, group_id: u64, needed: bool) -> Emotes {
    if !needed {
        return Emotes::new();
    }
    let Ok(url) = group_url(group_id, &["emotes"], &[]) else {
        return Emotes::new();
    };
    match fetch_value(client, &url, cookie).await {
        Ok(value) => parse_emotes(&value),
        Err(_) => {
            tracing::debug!(group_id, "Community reaction artwork could not be loaded");
            Emotes::new()
        }
    }
}

fn name_reactions<'a>(reactions: impl Iterator<Item = &'a mut ContentReaction>, emotes: &Emotes) {
    for reaction in reactions {
        if let Some((name, art)) = emotes.get(&reaction.emote_id) {
            reaction.name = name.replace('-', " ");
            reaction.image_url = art.clone();
        }
    }
}

pub async fn fetch_announcements(
    client: &RobloxClient,
    cookie: &str,
    group_id: u64,
    cursor: Option<&str>,
) -> Result<ContentPage<Announcement>, CoreError> {
    let url = group_url(group_id, &["announcements"], &paged_query(cursor)?)?;
    let mut page = parse_announcements(&fetch_value(client, &url, cookie).await?)?;
    let reacted = page.items.iter().any(|item| !item.reactions.is_empty());
    let ids: Vec<u64> = page
        .items
        .iter()
        .filter_map(|item| item.image_asset_id)
        .collect();
    let (emotes, images) = tokio::join!(
        emotes(client, cookie, group_id, reacted),
        asset_images(client, cookie, &ids)
    );
    for item in &mut page.items {
        item.image_url = item.image_asset_id.and_then(|id| images.get(&id)).cloned();
        name_reactions(item.reactions.iter_mut(), &emotes);
    }
    avatars(
        client,
        page.items.iter_mut().map(|item| &mut item.author).collect(),
    )
    .await;
    Ok(page)
}

pub async fn fetch_forum_categories(
    client: &RobloxClient,
    cookie: &str,
    group_id: u64,
) -> Result<Vec<ForumCategory>, CoreError> {
    let url = forum_url(group_id, &[], &[])?;
    parse_categories(&fetch_value(client, &url, cookie).await?)
}

/// Pinned posts lead. A post in both lists keeps the regular record when that
/// one carries the opening comment, which the pinned list may leave out.
fn merge_pinned(pinned: Vec<ForumPost>, mut regular: Vec<ForumPost>) -> Vec<ForumPost> {
    let mut posts: Vec<_> = pinned
        .into_iter()
        .map(|mut post| {
            if let Some(index) = regular.iter().position(|other| other.id == post.id) {
                let other = regular.remove(index);
                if other.first_comment_id.is_some() || post.first_comment_id.is_none() {
                    post = other;
                }
            }
            post.pinned = true;
            post
        })
        .collect();
    posts.append(&mut regular);
    posts
}

/// The first page leads with pinned posts, as Roblox's own page does.
pub async fn fetch_forum_posts(
    client: &RobloxClient,
    cookie: &str,
    group_id: u64,
    category_id: &str,
    cursor: Option<&str>,
) -> Result<ContentPage<ForumPost>, CoreError> {
    let mut query = paged_query(cursor)?;
    query.push(("includeCommentCount", "true"));
    let url = forum_url(group_id, &[category_id, "posts"], &query)?;
    let mut page = parse_posts(&fetch_value(client, &url, cookie).await?)?;
    if cursor.is_none() {
        let url = forum_url(
            group_id,
            &[category_id, "posts", "pinned"],
            &[("includeCommentCount", "true")],
        )?;
        match fetch_value(client, &url, cookie)
            .await
            .and_then(|value| parse_posts(&value))
        {
            Ok(pinned) => {
                page.items = merge_pinned(pinned.items, std::mem::take(&mut page.items));
            }
            Err(_) => page.warning = Some("Pinned posts could not be loaded.".into()),
        }
    }
    let reacted = page.items.iter().any(|post| !post.reactions.is_empty());
    let ids: Vec<u64> = page
        .items
        .iter()
        .flat_map(|post| post.image_asset_ids.iter().copied())
        .collect();
    let (emotes, images) = tokio::join!(
        emotes(client, cookie, group_id, reacted),
        asset_images(client, cookie, &ids)
    );
    for post in &mut page.items {
        post.image_urls = resolved(&post.image_asset_ids, &images);
        name_reactions(post.reactions.iter_mut(), &emotes);
    }
    avatars(
        client,
        page.items.iter_mut().map(|post| &mut post.author).collect(),
    )
    .await;
    Ok(page)
}

fn resolved(ids: &[u64], images: &HashMap<u64, String>) -> Vec<String> {
    ids.iter()
        .filter_map(|id| images.get(id).cloned())
        .collect()
}

/// Replies to a post, or to one reply thread when `thread_id` is a thread.
/// `first_comment_id` is the post's opening message, which is not repeated.
pub async fn fetch_forum_comments(
    client: &RobloxClient,
    cookie: &str,
    group_id: u64,
    category_id: &str,
    thread_id: &str,
    first_comment_id: Option<&str>,
    cursor: Option<&str>,
) -> Result<ContentPage<ForumComment>, CoreError> {
    let mut query = paged_query(cursor)?;
    if let Some(id) = first_comment_id {
        if !valid_forum_id(id) {
            return Err(invalid());
        }
        query.push(("commentId", id));
    }
    let url = forum_url(
        group_id,
        &[category_id, "posts", thread_id, "comments"],
        &query,
    )?;
    let mut page = parse_comments(&fetch_value(client, &url, cookie).await?)?;
    page.items
        .retain(|comment| Some(comment.id.as_str()) != first_comment_id);

    let mut ids = Vec::new();
    let mut reacted = false;
    for comment in &page.items {
        for entry in std::iter::once(comment).chain(&comment.replies) {
            ids.extend_from_slice(&entry.image_asset_ids);
            reacted |= !entry.reactions.is_empty();
        }
    }
    let (emotes, images) = tokio::join!(
        emotes(client, cookie, group_id, reacted),
        asset_images(client, cookie, &ids)
    );
    let mut authors = Vec::new();
    for comment in &mut page.items {
        comment.image_urls = resolved(&comment.image_asset_ids, &images);
        name_reactions(comment.reactions.iter_mut(), &emotes);
        authors.push(&mut comment.author);
        for reply in &mut comment.replies {
            reply.image_urls = resolved(&reply.image_asset_ids, &images);
            name_reactions(reply.reactions.iter_mut(), &emotes);
            authors.push(&mut reply.author);
        }
    }
    avatars(client, authors).await;
    Ok(page)
}

#[cfg(test)]
#[path = "content_tests.rs"]
mod tests;
