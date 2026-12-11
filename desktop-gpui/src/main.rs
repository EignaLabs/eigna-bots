#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eigna_bots_desktop::chat_selection::{
    chat_selection_key_bindings, ClearConversationSelection, CopyConversationSelection,
    SelectAllConversation,
};
use eigna_bots_desktop::pq_vault::install_pq_tls_provider;
use eigna_bots_desktop::theme::{load_brand_fonts, EmbeddedAssets};
use eigna_bots_desktop::views::shell::EignaBotsShell;
#[cfg(target_os = "macos")]
use gpui::SystemMenuType;
use gpui::{
    actions, prelude::*, px, size, App, Application, Bounds, KeyBinding, Menu, MenuItem,
    TitlebarOptions, WindowBackgroundAppearance, WindowBounds, WindowOptions,
};

actions!(eigna_bots, [Quit]);

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("eigna-bots {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if args.iter().any(|a| a == "--acp") {
        install_pq_tls_provider();
        if let Err(err) = eigna_bots_desktop::acp_server::run_stdio_acp() {
            eprintln!("eigna-bots --acp error: {err}");
            std::process::exit(1);
        }
        return;
    }
    if args.iter().any(|a| a == "--probe-local-node") {
        let detected = eigna_bots_desktop::local_detect::probe_eigna_local_node_engine_at(
            None,
            std::time::Duration::from_millis(
                eigna_bots_desktop::local_detect::EIGNA_LOCAL_NODE_PROBE_TIMEOUT_MS,
            ),
        );
        let mut state = eigna_bots_desktop::state::AppState::bootstrap();
        state.apply_detected_local_engines(vec![detected.clone()]);
        let attached = state
            .engine_accounts
            .iter()
            .find(|a| a.kind == eigna_bots_desktop::engines::EngineKind::EignaLocal)
            .cloned();
        let report = serde_json::json!({
            "version": env!("CARGO_PKG_VERSION"),
            "detected": detected,
            "autoAttachedAccount": attached,
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap_or_else(|_| "{}".into())
        );
        return;
    }

    install_pq_tls_provider();

    Application::new()
        .with_assets(EmbeddedAssets)
        .run(|cx: &mut App| {
            load_brand_fonts(cx);
            cx.on_action(|_: &Quit, cx: &mut App| cx.quit());
            #[cfg(target_os = "macos")]
            {
                cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
                cx.set_menus(vec![Menu {
                    name: "Eigna Bots".into(),
                    items: vec![
                        MenuItem::os_submenu("Services", SystemMenuType::Services),
                        MenuItem::separator(),
                        MenuItem::action("Quit Eigna Bots", Quit),
                    ],
                }]);
            }
            #[cfg(not(target_os = "macos"))]
            {
                cx.bind_keys([KeyBinding::new("ctrl-q", Quit, None)]);
                cx.set_menus(vec![Menu {
                    name: "Eigna Bots".into(),
                    items: vec![MenuItem::action("Quit Eigna Bots", Quit)],
                }]);
            }
            cx.bind_keys(chat_selection_key_bindings());

            #[cfg(debug_assertions)]
            let fixture_mode = std::env::var("EIGNA_BOTS_FIXTURE_MODE").as_deref() == Ok("1");
            #[cfg(not(debug_assertions))]
            let fixture_mode = false;

            let win_w = if fixture_mode {
                std::env::var("EIGNA_BOTS_FIXTURE_WIDTH")
                    .ok()
                    .and_then(|s| s.parse::<f32>().ok())
                    .unwrap_or(1240.0)
            } else {
                1240.0
            };
            let win_h = if fixture_mode {
                std::env::var("EIGNA_BOTS_FIXTURE_HEIGHT")
                    .ok()
                    .and_then(|s| s.parse::<f32>().ok())
                    .unwrap_or(820.0)
            } else {
                820.0
            };
            let bounds = Bounds::centered(None, size(px(win_w), px(win_h)), cx);
            #[cfg(target_os = "macos")]
            let window_background = WindowBackgroundAppearance::Blurred;
            #[cfg(not(target_os = "macos"))]
            let window_background = WindowBackgroundAppearance::Opaque;

            let window_handle = cx
                .open_window(
                    WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(bounds)),
                        window_background,
                        focus: !fixture_mode,
                        show: true,
                        titlebar: Some(TitlebarOptions {
                            title: Some("Eigna Bots".into()),
                            appears_transparent: cfg!(target_os = "macos"),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                    |_window, cx| {
                        #[cfg(debug_assertions)]
                        if fixture_mode {
                            return cx.new(EignaBotsShell::new_acp_fixture);
                        }
                        cx.new(EignaBotsShell::new)
                    },
                )
                .expect("open Eigna Bots GPUI window");

            // Fallback app-level handlers ensure Ctrl+A / Cmd+A / Ctrl+C / Cmd+C / Escape
            // still work even when no element in the window currently holds focus.
            let wh_select = window_handle;
            cx.on_action(move |_: &SelectAllConversation, cx: &mut App| {
                let _ = wh_select.update(cx, |shell, window, cx| {
                    shell.handle_select_all_conversation(window, cx);
                });
            });
            let wh_copy = window_handle;
            cx.on_action(move |_: &CopyConversationSelection, cx: &mut App| {
                let _ = wh_copy.update(cx, |shell, window, cx| {
                    shell.handle_copy_conversation_selection(window, cx);
                });
            });
            let wh_clear = window_handle;
            cx.on_action(move |_: &ClearConversationSelection, cx: &mut App| {
                let _ = wh_clear.update(cx, |shell, _window, cx| {
                    shell.handle_clear_conversation_selection(cx);
                });
            });
            if !fixture_mode {
                cx.activate(true);
            }
        });
}
