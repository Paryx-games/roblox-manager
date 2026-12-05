//! Community announcements and forums, read as one chosen account.

use std::future::Future;

use ram_core::{
    auth::RobloxClient,
    group_api::content::{self, Announcement, ContentPage, ForumCategory, ForumComment, ForumPost},
    CoreError,
};

use crate::{friends, state::AppState};

fn validate(group_id: u64, user_id: u64, ids: &[&str]) -> Result<(), String> {
    if group_id == 0 {
        return Err("Enter a valid Roblox group ID".into());
    }
    if user_id == 0 {
        return Err("Select an account to view this community".into());
    }
    if !ids.iter().all(|id| content::valid_forum_id(id)) {
        return Err("That forum item is not valid. Refresh the forum and try again.".into());
    }
    Ok(())
}

/// Runs one signed-in read, discarding the result if the account changed meanwhile.
async fn read<T, F, Fut>(
    state: &AppState,
    group_id: u64,
    user_id: u64,
    fetch: F,
) -> Result<T, String>
where
    F: FnOnce(RobloxClient, String) -> Fut,
    Fut: Future<Output = Result<T, CoreError>>,
{
    let (cookie, revision) = friends::credential(state, user_id).await?;
    let client = RobloxClient::new().map_err(|_| "Roblox client unavailable".to_string())?;
    let result = fetch(client, cookie).await;
    if !friends::current(state, user_id, revision) {
        return Err("The viewing account changed. Try again.".into());
    }
    result.map_err(|error| {
        let message = content::describe_error(&error);
        tracing::warn!(group_id, user_id, reason = %message, "Community content could not be loaded");
        message
    })
}

#[tauri::command]
pub async fn load_group_announcements(
    state: tauri::State<'_, AppState>,
    group_id: u64,
    user_id: u64,
    cursor: Option<String>,
) -> Result<ContentPage<Announcement>, String> {
    validate(group_id, user_id, &[])?;
    read(&state, group_id, user_id, |client, cookie| async move {
        content::fetch_announcements(&client, &cookie, group_id, cursor.as_deref()).await
    })
    .await
}

#[tauri::command]
pub async fn load_group_forum_categories(
    state: tauri::State<'_, AppState>,
    group_id: u64,
    user_id: u64,
) -> Result<Vec<ForumCategory>, String> {
    validate(group_id, user_id, &[])?;
    read(&state, group_id, user_id, |client, cookie| async move {
        content::fetch_forum_categories(&client, &cookie, group_id).await
    })
    .await
}

#[tauri::command]
pub async fn load_group_forum_posts(
    state: tauri::State<'_, AppState>,
    group_id: u64,
    user_id: u64,
    category_id: String,
    cursor: Option<String>,
) -> Result<ContentPage<ForumPost>, String> {
    validate(group_id, user_id, &[&category_id])?;
    read(&state, group_id, user_id, |client, cookie| async move {
        content::fetch_forum_posts(&client, &cookie, group_id, &category_id, cursor.as_deref())
            .await
    })
    .await
}

#[tauri::command]
pub async fn load_group_forum_comments(
    state: tauri::State<'_, AppState>,
    group_id: u64,
    user_id: u64,
    category_id: String,
    thread_id: String,
    first_comment_id: Option<String>,
    cursor: Option<String>,
) -> Result<ContentPage<ForumComment>, String> {
    let mut ids = vec![category_id.as_str(), thread_id.as_str()];
    ids.extend(first_comment_id.as_deref());
    validate(group_id, user_id, &ids)?;
    read(&state, group_id, user_id, |client, cookie| async move {
        content::fetch_forum_comments(
            &client,
            &cookie,
            group_id,
            &category_id,
            &thread_id,
            first_comment_id.as_deref(),
            cursor.as_deref(),
        )
        .await
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_reject_unusable_arguments_before_touching_a_credential() {
        assert!(validate(0, 1, &[]).is_err());
        assert!(validate(1, 0, &[]).is_err());
        assert!(validate(1, 1, &["../secrets"]).is_err());
        assert!(validate(1, 1, &["category-1", "thread-1"]).is_ok());
    }
}
