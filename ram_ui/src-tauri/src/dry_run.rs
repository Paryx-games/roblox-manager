//! Debug-only `--dry` mode: the real accounts are readable, but nothing is
//! saved, launched or sent. State writes are also blocked in `ram_core::storage`.

use tauri::ipc::Invoke;
use tauri::Runtime;

const BLOCKED_MESSAGE: &str = "Dry run: nothing was changed.";

/// Commands that only read. Anything missing from both lists is rejected, so a
/// new command is blocked until someone has checked it.
const READS: &[&str] = &[
    "logging_targets",
    "benchmark_ready",
    "store_status",
    "unlock_device",
    "unlock_password",
    "startup_status",
    "check_release_update",
    "get_settings",
    "list_accounts",
    "list_account_tags",
    "list_account_groups",
    "list_account_group_colors",
    "list_instances",
    "get_resource_monitor_settings",
    "get_client_launch_settings",
    "list_private_servers",
    "check_private_server",
    "cached_private_server_players",
    "cached_private_server_checks",
    "set_private_server_players_active",
    "list_launch_presets",
    "fetch_account_inventory",
    "search_connection_users",
    "refresh_account_presence",
    "search_groups",
    "load_group",
    "load_group_announcements",
    "load_group_forum_categories",
    "load_group_forum_posts",
    "load_group_forum_comments",
    "get_friends",
    "get_friend_requests",
    "get_friend_details",
    "get_session_history",
    "get_join_cleanups",
    "get_discord_notifications",
    "get_discord_destination_origins",
    "list_asset_workspace",
    "list_asset_universes",
    "list_asset_creators",
    "list_asset_creations",
    "get_roblox_privacy",
    "check_roblox_display_name",
];

/// Actions that return nothing, so the interface can be told they succeeded.
const PRETEND: &[&str] = &[
    "acknowledge_startup",
    "skip_release_update",
    "copy_account_cookie",
    "cancel_account_addition",
    "cancel_user_join",
    "upload_assets",
    "reveal_asset_file",
    "focus_instance",
    "kill_instance",
    "friend_action",
    "join_friend_game",
    "launch_accounts",
    "launch_account",
    "launch_private_server",
    "launch_launch_preset",
    "open_account_home",
    "open_account_url",
    "open_account_guide",
    "open_inventory_assets",
    "open_release_page",
    "open_discord_channel",
    "open_data_folder",
    "open_presets_folder",
    "open_group_challenge",
    "browse_as_account",
    "restart_app",
    "enable_multi_instance",
    "arrange_settings_windows",
    "arrange_account_windows",
    "rotate_mac_address",
    "set_primary_account",
    "set_account_disabled",
    "remove_account",
    "remove_private_server",
    "rename_private_server",
    "remove_launch_preset",
    "save_launch_preset",
    "create_account_group",
    "delete_account_group",
    "connection_action",
    "join_user_game",
    "save_discord_webhook",
    "remove_discord_webhook",
    "test_discord_webhook",
    "save_discord_notifications",
    "test_discord_destination",
    "change_password",
    "clear_password",
];

enum Outcome {
    Run,
    Pretend,
    Block,
}

fn outcome(command: &str) -> Outcome {
    if READS.contains(&command) {
        Outcome::Run
    } else if PRETEND.contains(&command) {
        Outcome::Pretend
    } else {
        Outcome::Block
    }
}

pub fn guard<R: Runtime>(
    handler: impl Fn(Invoke<R>) -> bool + Send + Sync + 'static,
) -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    move |invoke| {
        if !ram_core::storage::is_dry_run() {
            return handler(invoke);
        }
        match outcome(invoke.message.command()) {
            Outcome::Run => handler(invoke),
            Outcome::Pretend => {
                tracing::info!(command = invoke.message.command(), "Dry run skipped");
                invoke.resolver.resolve(());
                true
            }
            Outcome::Block => {
                tracing::info!(command = invoke.message.command(), "Dry run blocked");
                invoke.resolver.reject(BLOCKED_MESSAGE);
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_never_reach_the_real_handler() {
        for command in PRETEND.iter().copied().chain([
            "add_account",
            "sign_out_account_sessions",
            "revalidate_accounts",
            "reset_account_store",
            "install_release_update",
            "kill_all_accounts",
            "save_settings",
            "set_startup_with_windows",
            "future_command",
        ]) {
            assert!(!matches!(outcome(command), Outcome::Run), "{command}");
        }
    }
}
