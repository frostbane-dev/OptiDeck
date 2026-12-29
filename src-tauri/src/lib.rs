pub mod commands;
pub mod core;
pub mod crash;

use commands::cache_cmds::{
    check_cache_status, cleanup_cache, clear_custom_optiscaler_dll, delete_cached_component,
    get_app_settings, import_custom_optiscaler_dll, import_local_mods_folder, set_app_language,
    set_cache_directory, set_github_token, set_optiscaler_channel, update_cache,
};
use commands::catalog_cmds::{
    add_custom_mod, export_custom_mods, get_catalog_view, import_custom_mods, remove_custom_mod,
    set_custom_sources_file, sync_component, sync_preset, update_component_repo, AppState,
};
use commands::extras_cmds::{
    apply_game_dll_override, delete_dll_version, delete_ini_preset, get_game_dll_overrides,
    import_dll_version, list_dll_versions, list_ini_presets, rename_ini_preset, save_ini_preset,
};
use commands::game_cmds::{
    export_portable_pack, extract_exe_icon_data_url, generate_profile_config,
    get_available_profiles, get_game_status, get_global_ini_config, get_launch_options,
    hot_swap_game_dll, hot_swap_proxy_dll, install_game_bundle, install_to_game, launch_game_exe,
    open_external_url, open_folder_in_explorer, read_image_data_url, read_optiscaler_ini,
    read_optiscaler_log, save_global_ini_config, scan_game, scan_game_libraries,
    set_game_exe_override, uninstall_from_game, uninstall_game_bundle, update_all_games,
    write_optiscaler_ini,
};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    crash::install_panic_hook();
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            get_catalog_view,
            set_custom_sources_file,
            update_component_repo,
            add_custom_mod,
            remove_custom_mod,
            export_custom_mods,
            import_custom_mods,
            sync_component,
            sync_preset,
            scan_game,
            get_available_profiles,
            generate_profile_config,
            install_game_bundle,
            uninstall_game_bundle,
            check_cache_status,
            cleanup_cache,
            update_cache,
            delete_cached_component,
            get_app_settings,
            set_app_language,
            set_github_token,
            import_custom_optiscaler_dll,
            clear_custom_optiscaler_dll,
            set_optiscaler_channel,
            set_cache_directory,
            import_local_mods_folder,
            get_game_status,
            set_game_exe_override,
            get_launch_options,
            install_to_game,
            update_all_games,
            uninstall_from_game,
            export_portable_pack,
            open_folder_in_explorer,
            open_external_url,
            launch_game_exe,
            get_global_ini_config,
            save_global_ini_config,
            read_optiscaler_ini,
            write_optiscaler_ini,
            hot_swap_proxy_dll,
            hot_swap_game_dll,
            list_ini_presets,
            save_ini_preset,
            rename_ini_preset,
            delete_ini_preset,
            list_dll_versions,
            import_dll_version,
            delete_dll_version,
            get_game_dll_overrides,
            apply_game_dll_override,
            read_image_data_url,
            extract_exe_icon_data_url,
            scan_game_libraries,
            read_optiscaler_log,
        ])
        .run(tauri::generate_context!());

    if let Err(e) = result {
        crash::log_fatal("tauri::Builder::run", &e.to_string());
    }
}
