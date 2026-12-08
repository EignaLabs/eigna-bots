#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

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

            cx.open_window(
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
            if !fixture_mode {
                cx.activate(true);
            }
        });
}
