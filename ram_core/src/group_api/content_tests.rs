use serde_json::json;

use super::*;

#[test]
fn announcements_keep_formatting_author_image_and_reactions() {
    let slate = json!({
        "type": "document",
        "children": [
            { "type": "heading-large", "children": [{ "text": "Patch" }] },
            { "type": "block-text", "children": [
                { "text": "Now " },
                { "text": "live", "bold": true, "italic": true },
                { "type": "link", "url": "https://example.invalid/notes", "children": [{ "text": "" }] }
            ] },
            { "type": "unordered-list", "children": [
                { "type": "list-item", "children": [{ "text": "One" }] }
            ] }
        ]
    });
    let page = parse_announcements(&json!({
        "data": [{
            "id": "synthetic-announcement",
            "name": "Original",
            "nameToDisplay": "Translated",
            "createdAt": "2026-01-02T03:04:05Z",
            "createdBy": 42,
            "creatorInfo": { "displayName": "Synthetic", "hasVerifiedBadge": true, "groupRoleName": "Owner" },
            "message": {
                "content": { "plainText": "Patch\nNow live", "slate": slate.to_string() },
                "media": { "assetId": "123" },
                "reactions": [
                    { "emoteId": "emote-1", "reactionCount": 2, "areReactionCountsVisible": true },
                    { "emoteId": "emote-2", "reactionCount": 9, "hasUserAppliedReaction": true }
                ]
            }
        }],
        "nextPageCursor": "next"
    }))
    .unwrap();

    assert_eq!(page.next_cursor.as_deref(), Some("next"));
    let item = &page.items[0];
    assert_eq!(item.title, "Translated");
    assert_eq!(item.author.user_id, Some(42));
    assert_eq!(item.author.name, "Synthetic");
    assert_eq!(item.author.role.as_deref(), Some("Owner"));
    assert!(item.author.verified);
    assert_eq!(item.image_asset_id, Some(123));
    assert_eq!(item.content.blocks.len(), 3);
    assert_eq!(item.content.blocks[0].kind, RichKind::Heading);
    let paragraph = &item.content.blocks[1];
    assert!(paragraph.children[1].bold && paragraph.children[1].italic);
    assert_eq!(paragraph.children[2].kind, RichKind::Link);
    assert_eq!(
        paragraph.children[2].url.as_deref(),
        Some("https://example.invalid/notes")
    );
    assert_eq!(item.content.blocks[2].kind, RichKind::BulletList);
    // most used first
    assert_eq!(item.reactions[0].emote_id, "emote-2");
    assert!(item.reactions[0].mine);
    assert_eq!(item.reactions[1].count, 2);
}

#[test]
fn rich_text_rejects_unsafe_links_and_falls_back_to_plain_text() {
    let content = parse_content(
        Some(&json!({
            "plainText": "plain",
            "slate": { "type": "document", "children": [
                { "type": "link", "url": "javascript:alert(1)", "children": [{ "text": "x" }] }
            ] }
        })),
        None,
    );
    assert!(content.blocks[0].url.is_none());

    let content = parse_content(
        Some(&json!({ "plainText": "plain", "slate": "{not json" })),
        None,
    );
    assert_eq!(content.text, "plain");
    assert!(content.blocks.is_empty());
}

#[test]
fn deeply_nested_rich_text_is_bounded() {
    let mut node = json!({ "text": "leaf" });
    for _ in 0..60 {
        node = json!({ "type": "blockquote", "children": [node] });
    }
    let content = parse_content(
        Some(&json!({ "plainText": "leaf", "slate": { "type": "document", "children": [node] } })),
        None,
    );
    // too deep to show faithfully, so the plain text is used instead
    assert!(content.blocks.is_empty());
    assert_eq!(content.text, "leaf");
}

#[test]
fn forum_posts_read_the_title_body_and_author_roblox_actually_sends() {
    let page = parse_posts(&json!({
        "data": [{
            "id": "post-1",
            "categoryId": "category-1",
            "name": "Synthetic title",
            "createdAt": "2026-01-02T03:04:05Z",
            "createdBy": "42",
            "commentCount": 4,
            "isPinned": true,
            "isLocked": true,
            "firstComment": {
                "id": "comment-1",
                "content": { "plainText": "Synthetic body" },
                "creatorInfo": { "displayName": "Writer" },
                "mediaAttachments": [{ "assetId": 7 }, { "assetId": "bad" }]
            }
        }],
        "nextPageCursor": ""
    }))
    .unwrap();

    assert!(page.next_cursor.is_none());
    let post = &page.items[0];
    assert_eq!(post.title, "Synthetic title");
    assert_eq!(post.content.text, "Synthetic body");
    assert_eq!(post.author.name, "Writer");
    assert_eq!(post.author.user_id, Some(42));
    assert_eq!(post.first_comment_id.as_deref(), Some("comment-1"));
    // the opening message is counted by roblox but is not a reply
    assert_eq!(post.reply_count, Some(3));
    assert!(post.pinned && post.locked);
    assert_eq!(post.image_asset_ids, vec![7]);
}

#[test]
fn comments_keep_nested_replies_and_their_cursor() {
    let page = parse_comments(&json!({
        "data": [{
            "id": "comment-2",
            "content": { "plainText": "Reply" },
            "threadId": "thread-1",
            "threadComments": {
                "comments": [{ "id": "comment-3", "content": { "plainText": "Nested" } }],
                "nextPageCursor": "more",
                "hasMore": true
            }
        }]
    }))
    .unwrap();
    let comment = &page.items[0];
    assert_eq!(comment.thread_id.as_deref(), Some("thread-1"));
    assert_eq!(comment.replies[0].content.text, "Nested");
    assert_eq!(comment.replies_cursor.as_deref(), Some("more"));
    assert!(comment.has_more_replies);
    assert_eq!(comment.author.name, "Unknown author");
}

#[test]
fn unexpected_shapes_are_errors_instead_of_empty_feeds() {
    for value in [
        json!({}),
        json!({ "data": null }),
        json!({ "data": [{ "unexpected": true }] }),
    ] {
        assert!(parse_posts(&value).is_err(), "{value}");
        assert!(parse_announcements(&value).is_err(), "{value}");
        assert!(parse_comments(&value).is_err(), "{value}");
        assert!(parse_categories(&value).is_err(), "{value}");
    }
    assert!(parse_posts(&json!({ "data": [] }))
        .unwrap()
        .items
        .is_empty());
}

#[test]
fn categories_follow_rank_and_skip_identifiers_unsafe_for_urls() {
    let categories = parse_categories(&json!({
        "data": [
            { "id": "b", "name": "Second", "rank": 2 },
            { "id": "../escape", "name": "Bad", "rank": 0 },
            { "id": "a", "name": "First", "rank": 1, "description": "About" }
        ]
    }))
    .unwrap();
    let names: Vec<_> = categories.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["First", "Second"]);
    assert_eq!(categories[0].description, "About");
}

#[test]
fn identifiers_and_cursors_are_validated_before_reaching_a_url() {
    assert!(valid_forum_id("0f8fad5b-d9cb-469f-a165-70867728950e"));
    for bad in ["", "a/b", "a?b", "..", &"a".repeat(65)] {
        assert!(!valid_forum_id(bad), "{bad}");
    }
    let url = forum_url(
        1,
        &["category", "posts"],
        &[("limit", "10"), ("cursor", "a&b=c")],
    )
    .unwrap();
    assert_eq!(
        url,
        "https://groups.roblox.com/v1/groups/1/forums/category/posts?limit=10&cursor=a%26b%3Dc"
    );
    assert!(forum_url(1, &["../x"], &[]).is_err());
}

#[test]
fn emotes_resolve_to_roblox_reaction_art_by_name() {
    let emotes = parse_emotes(&json!({
        "emoteSets": [{ "emotes": [
            { "id": "one", "name": "love" },
            { "id": "two", "name": "something-new" }
        ] }]
    }));
    assert!(emotes["one"]
        .1
        .as_deref()
        .unwrap()
        .ends_with("reaction_love.png"));
    assert!(emotes["two"].1.is_none());
}

#[test]
fn failures_explain_themselves_without_echoing_roblox_bodies() {
    let secret = "synthetic-response-body";
    let rejected = describe_error(&CoreError::CookieRejectedWithReason(secret.into()));
    assert!(rejected.contains("permission"));
    // an ambiguous rejection points at the login as well as the access
    assert!(rejected.contains("Accounts page"));
    assert!(!rejected.contains(secret));
    let challenged = describe_error(&CoreError::CookieRejectedWithReason(format!(
        "{CHALLENGE_MARKER}{secret}"
    )));
    assert!(challenged.contains("verification"));
    for (status, expected) in [
        (401, "sign"),
        (403, "permission"),
        (404, "not available"),
        (500, "problem"),
        (200, "unexpected"),
    ] {
        let message = describe_error(&CoreError::RobloxApi {
            status,
            message: secret.into(),
        });
        assert!(message.contains(expected), "{status}: {message}");
        assert!(!message.contains(secret));
    }
    assert!(describe_error(&CoreError::RateLimited).contains("rate limit"));
}

#[test]
fn rich_text_and_plain_text_come_from_the_same_source() {
    let original = json!({
        "plainText": "original",
        "slate": { "type": "document", "children": [{ "type": "paragraph", "children": [{ "text": "original" }] }] }
    });
    // a translation with only plain text must not be shadowed by the original's blocks
    let content = parse_content(Some(&original), Some(&json!({ "plainText": "translated" })));
    assert_eq!(content.text, "translated");
    assert!(content.blocks.is_empty());

    // a translated document with nothing usable falls through to the original
    let hollow = json!({ "slate": { "type": "document", "children": [] } });
    let content = parse_content(Some(&original), Some(&hollow));
    assert_eq!(content.text, "original");
    assert_eq!(content.blocks.len(), 1);
}

fn synthetic_post(id: &str, first_comment: Option<&str>) -> ForumPost {
    parse_post(&json!({
        "id": id,
        "name": "title",
        "firstComment": first_comment.map(|comment| json!({ "id": comment, "content": { "plainText": "body" } })),
    }))
    .expect("synthetic post parses")
}

#[test]
fn pinned_merge_keeps_the_record_that_has_the_opening_comment() {
    let merged = merge_pinned(
        vec![synthetic_post("2", None), synthetic_post("9", None)],
        vec![
            synthetic_post("1", Some("11")),
            synthetic_post("2", Some("22")),
        ],
    );
    let ids: Vec<_> = merged.iter().map(|post| post.id.as_str()).collect();
    assert_eq!(ids, ["2", "9", "1"]);
    assert!(merged[0].pinned && merged[1].pinned && !merged[2].pinned);
    assert_eq!(merged[0].first_comment_id.as_deref(), Some("22"));
    assert_eq!(merged[0].content.text, "body");

    // the pinned record wins only when the regular one has no opening comment
    let merged = merge_pinned(
        vec![synthetic_post("2", Some("22"))],
        vec![synthetic_post("2", None)],
    );
    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0].first_comment_id.as_deref(), Some("22"));
}
