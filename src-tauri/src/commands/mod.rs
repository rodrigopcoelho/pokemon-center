//! Tauri command handlers — the only IPC surface. Handlers stay thin:
//! validate input, call domain services, return typed results or `AppError`.

pub mod achievements;
pub mod app;
pub mod library;
pub mod pokemon;

#[macro_export]
macro_rules! command_handlers {
    () => {
        tauri::generate_handler![
            $crate::commands::app::get_app_info,
            $crate::commands::app::get_settings,
            $crate::commands::app::save_settings,
            $crate::commands::app::get_emulator_config,
            $crate::commands::app::save_emulator_config,
            $crate::commands::app::set_library_location,
            $crate::commands::app::get_species_list,
            $crate::commands::app::get_diagnostics,
            $crate::commands::app::check_database,
            $crate::commands::app::backup_database,
            $crate::commands::app::open_folder,
            $crate::commands::app::reveal_path,
            $crate::commands::app::open_external,
            $crate::commands::library::rescan_library,
            $crate::commands::library::list_games,
            $crate::commands::library::list_catalog,
            $crate::commands::library::list_hack_catalog,
            $crate::commands::library::get_game_detail,
            $crate::commands::library::set_favorite,
            $crate::commands::library::set_completed,
            $crate::commands::library::set_game_overrides,
            $crate::commands::library::set_hack_options,
            $crate::commands::library::set_game_core,
            $crate::commands::library::get_emulator_status,
            $crate::commands::library::launch_game,
            $crate::commands::library::get_running_game,
            $crate::commands::library::recent_sessions,
            $crate::commands::library::list_backups,
            $crate::commands::library::create_backup,
            $crate::commands::library::restore_backup,
            $crate::commands::library::delete_backup,
            $crate::commands::library::import_save_file,
            $crate::commands::pokemon::get_collection,
            $crate::commands::pokemon::get_save_contents,
            $crate::commands::pokemon::list_vault_boxes,
            $crate::commands::pokemon::list_vault_pokemon,
            $crate::commands::pokemon::create_vault_box,
            $crate::commands::pokemon::rename_vault_box,
            $crate::commands::pokemon::delete_vault_box,
            $crate::commands::pokemon::move_vault_pokemon,
            $crate::commands::pokemon::export_vault_pokemon,
            $crate::commands::pokemon::import_vault_pokemon,
            $crate::commands::pokemon::preview_transfer,
            $crate::commands::pokemon::execute_transfer,
            $crate::commands::pokemon::list_transfers,
            $crate::commands::achievements::ra_test_connection,
            $crate::commands::achievements::get_game_achievements,
            $crate::commands::achievements::get_cached_achievements,
            $crate::commands::achievements::set_ra_game_id,
        ]
    };
}
