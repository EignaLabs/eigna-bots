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

            let bounds = Bounds::centered(None, size(px(1240.0), px(820.0)), cx);
            #[cfg(target_os = "macos")]
            let window_background = WindowBackgroundAppearance::Blurred;
            #[cfg(not(target_os = "macos"))]
            let window_background = WindowBackgroundAppearance::Opaque;

            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_background,
                    titlebar: Some(TitlebarOptions {
                        title: Some("Eigna Bots".into()),
                        appears_transparent: cfg!(target_os = "macos"),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                |_window, cx| cx.new(EignaBotsShell::new),
            )
            .expect("open Eigna Bots GPUI window");
            cx.activate(true);
        });
}
