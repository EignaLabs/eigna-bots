use crate::avatar::image_for_coworker;
use crate::devices::{resolve_device_transport, DeviceTransport, WorkspaceDevice};
use crate::state::SandboxRuntimeMode;
use crate::theme::EignaBotsTheme;
use crate::views::{chat::ActionIconTooltip, coworkers::open_coworker_chat, shell::EignaBotsShell};
use gpui::{
    div, img, prelude::*, px, svg, AnyElement, Context, FontWeight, ObjectFit, SharedString,
};

fn transport_colors(
    transport: DeviceTransport,
    theme: &EignaBotsTheme,
) -> (gpui::Rgba, gpui::Rgba) {
    match transport {
        DeviceTransport::Local => (theme.ok_bg, theme.ok_ink),
        DeviceTransport::TailscaleDirect => (theme.ok_bg, theme.ok_ink),
        DeviceTransport::LanDirect => (theme.info_bg, theme.info_ink),
        DeviceTransport::IrohP2p => (theme.info_bg, theme.info_ink),
        DeviceTransport::PqGatewayRelay => (theme.sunk, theme.soft),
    }
}

pub fn render_devices(
    shell: &EignaBotsShell,
    theme: &EignaBotsTheme,
    cx: &mut Context<EignaBotsShell>,
) -> AnyElement {
    let state = &shell.state;
    let current = &state.current_device;
    let online_count = state.online_device_count();
    let syncing = state.syncing_devices;
    let sync_detail = state.last_device_sync_detail.clone();

    let spec_tile = |label: &'static str, value: String, mono: bool| {
        let mut val_el = div()
            .max_w(px(195.0))
            .truncate()
            .text_size(px(11.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.ink);
        if mono {
            val_el = val_el.font_family(crate::theme::ui_mono_font_family());
        }
        div()
            .flex_1()
            .min_w(px(230.0))
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .px_3()
            .py_2()
            .rounded_lg()
            .bg(theme.surface_2)
            .border_1()
            .border_color(theme.hairline_subtle)
            .child(div().text_xs().text_color(theme.muted).child(label))
            .child(val_el.child(value))
    };

    // Hosted Bots on this computer
    let local_bots: Vec<(String, String)> = state
        .bots_hosted_on_device(&current.device_id)
        .into_iter()
        .map(|cw| (cw.id.clone(), cw.name.clone()))
        .collect();

    let this_device_card = div()
        .flex()
        .flex_col()
        .gap_3p5()
        .p_5()
        .rounded_xl()
        .bg(theme.surface_1)
        .border_1()
        .border_color(theme.line)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .flex_wrap()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2p5()
                        .child(
                            div()
                                .size(px(9.0))
                                .rounded_full()
                                .bg(theme.ok_ink)
                                .flex_shrink_0(),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(1.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_size(px(15.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.ink)
                                                .child(current.effective_name()),
                                        )
                                        .child(
                                            div()
                                                .px_2()
                                                .py(px(1.5))
                                                .rounded_full()
                                                .bg(theme.ok_bg)
                                                .text_size(px(11.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.ok_ink)
                                                .child("This device"),
                                        ),
                                )
                                .child(div().text_xs().text_color(theme.soft).child(format!(
                                    "{} · {} · Online",
                                    current.platform_summary(),
                                    current.hostname
                                ))),
                        ),
                )
                .child({
                    let tip_theme = *theme;
                    let tip_label = if syncing {
                        "Syncing…"
                    } else {
                        "Sync devices"
                    };
                    div()
                        .id("devices-sync-btn")
                        .w(px(32.0))
                        .h(px(32.0))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .bg(if syncing { theme.sunk } else { theme.accent })
                        .hover(|s| s.opacity(0.88))
                        .when(syncing, |el| el.opacity(0.6))
                        .tooltip(move |_window, cx| {
                            cx.new(|_| ActionIconTooltip {
                                label: SharedString::from(tip_label),
                                theme: tip_theme,
                            })
                            .into()
                        })
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.trigger_sync_devices(true, cx);
                        }))
                        .child(
                            svg()
                                .path("icons/refresh-cw.svg")
                                .size(px(15.0))
                                .text_color(if syncing {
                                    theme.muted
                                } else {
                                    theme.accent_ink
                                }),
                        )
                }),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(spec_tile(
                    "Tailscale IP",
                    current
                        .tailscale_ip
                        .clone()
                        .unwrap_or_else(|| "Not detected".into()),
                    true,
                ))
                .child(spec_tile(
                    "LAN IP",
                    current
                        .lan_ip
                        .clone()
                        .unwrap_or_else(|| "Not detected".into()),
                    true,
                ))
                .child(spec_tile("Mesh Node ID", current.short_iroh_id(), true))
                .child(spec_tile("PQ Key", current.short_pq_fingerprint(), true)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.muted)
                        .child(format!(
                            "Bots running on this device ({})",
                            local_bots.len()
                        )),
                )
                .child(div().flex().items_center().flex_wrap().gap_1p5().children(
                    local_bots.into_iter().map(|(bot_id, bot_name)| {
                        let open_id = bot_id.clone();
                        div()
                            .id(SharedString::from(format!("dev-local-bot-{bot_id}")))
                            .px_2p5()
                            .py(px(3.5))
                            .rounded_full()
                            .cursor_pointer()
                            .bg(theme.surface_2)
                            .border_1()
                            .border_color(theme.line)
                            .hover(|s| s.bg(theme.raised))
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.ink)
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                if open_coworker_chat(&mut this.state, &open_id) {
                                    this.update_composer_placeholder(cx);
                                    this.persist_state();
                                    cx.notify();
                                }
                            }))
                            .child(div().size(px(6.0)).rounded_full().bg(theme.ok_ink))
                            .child(bot_name)
                    }),
                )),
        )
        .when_some(sync_detail, |el, detail| {
            el.child(div().text_xs().text_color(theme.muted).child(detail))
        });

    // Peer devices (all workspace devices other than this computer)
    let peers: Vec<&WorkspaceDevice> = state
        .workspace_devices
        .iter()
        .filter(|d| !d.is_current_device && d.device_id != current.device_id)
        .collect();

    let peers_card = div()
        .flex()
        .flex_col()
        .gap_3()
        .p_5()
        .rounded_xl()
        .bg(theme.surface_1)
        .border_1()
        .border_color(theme.line)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.ink)
                        .child("Workspace devices"),
                )
                .child(
                    div()
                        .px_2p5()
                        .py(px(2.0))
                        .rounded_full()
                        .bg(theme.ok_bg)
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.ok_ink)
                        .child(format!("{online_count} online")),
                ),
        )
        .child(
            div()
                .text_xs()
                .line_height(px(17.0))
                .text_color(theme.soft)
                .child("Peers communicate directly over Tailscale or local LAN when present, or automatically over peer-to-peer QUIC mesh and encrypted relay wrapped in eigna:// post-quantum encryption."),
        )
        .child(if peers.is_empty() {
            div()
                .p_3p5()
                .rounded_lg()
                .bg(theme.surface_2)
                .border_1()
                .border_color(theme.hairline_subtle)
                .text_xs()
                .line_height(px(18.0))
                .text_color(theme.soft)
                .child("No other computers signed in yet. Open Eigna Bots on another Mac, Linux workstation, or phone with the same workspace account to see it appear here automatically.")
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap_2p5()
                .children(peers.into_iter().map(|peer| {
                    let transport = resolve_device_transport(current, peer);
                    let (t_bg, t_ink) = transport_colors(transport, theme);
                    let dot_color = if peer.online {
                        theme.ok_ink
                    } else {
                        theme.muted
                    };
                    let status_text = if peer.online {
                        "Online".to_string()
                    } else if peer.last_seen_at.trim().is_empty() {
                        "Offline".to_string()
                    } else {
                        format!("Offline · Last seen {}", peer.last_seen_at)
                    };
                    let net_detail = match (&peer.tailscale_ip, &peer.lan_ip) {
                        (Some(ts), Some(lan)) => format!("Tailscale {ts} · LAN {lan}"),
                        (Some(ts), None) => format!("Tailscale {ts}"),
                        (None, Some(lan)) => format!("LAN {lan}"),
                        (None, None) => format!("Node {}", peer.short_iroh_id()),
                    };
                    let peer_bots: Vec<String> = {
                        let local_assigned: Vec<String> = state
                            .bots_hosted_on_device(&peer.device_id)
                            .into_iter()
                            .map(|cw| cw.name.clone())
                            .collect();
                        if !local_assigned.is_empty() {
                            local_assigned
                        } else {
                            peer.hosted_bot_ids
                                .iter()
                                .map(|id| {
                                    state
                                        .coworker_by_id(id)
                                        .map(|cw| cw.name.clone())
                                        .unwrap_or_else(|| id.clone())
                                })
                                .collect()
                        }
                    };

                    div()
                        .p_3p5()
                        .rounded_lg()
                        .bg(theme.surface_2)
                        .border_1()
                        .border_color(theme.line)
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .flex_wrap()
                                .gap_2()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .size(px(8.0))
                                                .rounded_full()
                                                .bg(dot_color)
                                                .flex_shrink_0(),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(13.5))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.ink)
                                                .child(peer.effective_name()),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.muted)
                                                .child(peer.platform_summary()),
                                        ),
                                )
                                .child(
                                    div()
                                        .px_2p5()
                                        .py(px(2.0))
                                        .rounded_full()
                                        .bg(t_bg)
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(t_ink)
                                        .child(transport.badge_label()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .flex_wrap()
                                .gap_2()
                                .child(div().text_xs().text_color(theme.soft).child(status_text))
                                .child(
                                    div()
                                        .font_family(crate::theme::ui_mono_font_family())
                                        .text_size(px(11.0))
                                        .text_color(theme.muted)
                                        .child(net_detail),
                                ),
                        )
                        .when(!peer_bots.is_empty(), |el| {
                            el.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .flex_wrap()
                                    .gap_1p5()
                                    .children(peer_bots.into_iter().map(|b| {
                                        div()
                                            .px_2()
                                            .py(px(2.0))
                                            .rounded_full()
                                            .bg(theme.surface)
                                            .border_1()
                                            .border_color(theme.line)
                                            .text_size(px(11.0))
                                            .text_color(theme.ink)
                                            .child(b)
                                    })),
                            )
                        })
                }))
                .into_any_element()
        });

    // Bot Device Assignment card: pick which Device (or Cloud VM) hosts each Bot
    let all_devices: Vec<(String, String, bool)> = state
        .workspace_devices
        .iter()
        .map(|d| {
            (
                d.device_id.clone(),
                d.effective_name(),
                d.online || d.is_current_device,
            )
        })
        .collect();

    let bot_assignment_rows: Vec<_> = state
        .coworkers
        .iter()
        .map(|cw| {
            let bot_img = image_for_coworker(&state.company, cw);
            let placement = state.bot_device_placement(&cw.id);
            let is_cloud = cw.runtime_mode == SandboxRuntimeMode::EignaCloud;
            let cw_id_cloud = cw.id.clone();

            div()
                .p_3()
                .rounded_lg()
                .bg(theme.surface_2)
                .border_1()
                .border_color(theme.hairline_subtle)
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2p5()
                                .child(
                                    div()
                                        .size(px(28.0))
                                        .rounded_full()
                                        .overflow_hidden()
                                        .bg(theme.sunk)
                                        .border_1()
                                        .border_color(theme.line)
                                        .child(
                                            img(bot_img)
                                                .size_full()
                                                .rounded_full()
                                                .object_fit(ObjectFit::Cover),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.ink)
                                        .child(cw.name.clone()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .px_2()
                                .py(px(2.0))
                                .rounded_full()
                                .bg(if placement.online {
                                    theme.ok_bg
                                } else {
                                    theme.sunk
                                })
                                .child(div().size(px(6.0)).rounded_full().bg(if placement.online {
                                    theme.ok_ink
                                } else {
                                    theme.muted
                                }))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(if placement.online {
                                            theme.ok_ink
                                        } else {
                                            theme.muted
                                        })
                                        .child(placement.label.clone()),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap_1p5()
                        .children(all_devices.iter().map(|(dev_id, dev_name, dev_online)| {
                            let active = !is_cloud
                                && placement.device_id.as_deref() == Some(dev_id.as_str());
                            let bot_id = cw.id.clone();
                            let assign_dev_id = dev_id.clone();
                            div()
                                .id(SharedString::from(format!(
                                    "dev-assign-{bot_id}-{assign_dev_id}"
                                )))
                                .px_2p5()
                                .py(px(3.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(if active { theme.accent } else { theme.surface })
                                .border_1()
                                .border_color(if active { theme.accent } else { theme.line })
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if active { theme.accent_ink } else { theme.ink })
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    this.assign_coworker_host_device(
                                        &bot_id,
                                        Some(assign_dev_id.clone()),
                                        cx,
                                    );
                                }))
                                .child(div().size(px(6.0)).rounded_full().bg(if active {
                                    theme.accent_ink
                                } else if *dev_online {
                                    theme.ok_ink
                                } else {
                                    theme.muted
                                }))
                                .child(dev_name.clone())
                        }))
                        .child(
                            div()
                                .id(SharedString::from(format!("dev-assign-cloud-{}", cw.id)))
                                .px_2p5()
                                .py(px(3.0))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(if is_cloud {
                                    theme.accent
                                } else {
                                    theme.surface
                                })
                                .border_1()
                                .border_color(if is_cloud { theme.accent } else { theme.line })
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if is_cloud {
                                    theme.accent_ink
                                } else {
                                    theme.soft
                                })
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    this.set_coworker_runtime_mode(
                                        &cw_id_cloud,
                                        SandboxRuntimeMode::EignaCloud,
                                        cx,
                                    );
                                }))
                                .child("Eigna Cloud · Isolated VM"),
                        ),
                )
        })
        .collect();

    let bot_assignment_card = div()
        .flex()
        .flex_col()
        .gap_3()
        .p_5()
        .rounded_xl()
        .bg(theme.surface_1)
        .border_1()
        .border_color(theme.line)
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.ink)
                        .child("Bot device assignment"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.soft)
                        .child("Choose which computer or isolated cloud VM runs each Bot."),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .children(bot_assignment_rows),
        );

    div()
        .flex()
        .flex_col()
        .gap_4()
        .child(this_device_card)
        .child(peers_card)
        .child(bot_assignment_card)
        .into_any_element()
}
