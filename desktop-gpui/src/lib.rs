pub mod acp;
pub mod acp_server;
pub mod api;
pub mod avatar;
pub mod bot_skills;
pub mod bot_spawner;
pub mod bot_sync;
pub mod bot_voice;
pub mod canvas_artifacts;
pub mod chat_selection;
pub mod clipboard_media;
pub mod cloud_vms;
pub mod cross_harness_learning;
pub mod devices;
pub mod engines;
pub mod executor;
pub mod handoff_callback;
pub mod harness_icons;
pub mod i18n;
pub mod imports;
pub mod joined_memory;
pub mod local_channels;
pub mod local_detect;
pub mod local_harness_tools;
pub mod local_sessions;
pub mod mcp_client;
pub mod permissions;
pub mod plugin_icons;
pub mod plugin_oauth_client;
pub mod plugin_runtime;
pub mod plugins;
pub mod pq_auth;
pub mod pq_vault;
pub mod privacy_shield;
pub mod router;
pub mod routines;
pub mod secretary_graph;
pub mod state;
pub mod storage;
pub mod text_input;
pub mod theme;
pub mod turns;
pub mod updater;
pub mod vault_sync;
pub mod video_audio;
pub mod views;
pub mod vm_runtime;
pub mod voice_recorder;
pub mod whats_new;
pub mod zk_data;

#[cfg(test)]
mod tests {
    #[test]
    fn crate_version_matches_release_v0_24_1() {
        assert_eq!(env!("CARGO_PKG_VERSION"), "0.24.1");
    }
}
