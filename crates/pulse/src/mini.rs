//! Compact layout uses the existing transport and progress entities.
use gpui::{App, InteractiveElement, IntoElement, ParentElement, Styled, Window, px, size};

pub fn toggle(window: &mut Window, cx: &mut App) {
    if compact(window) {
        let (w, h) = crate::window_size_for(cx);
        window.resize(size(px(w), px(h)));
    } else {
        window.resize(size(px(480.), px(174.)));
    }
}

pub fn compact(window: &Window) -> bool {
    let size = window.viewport_size();
    size.width < px(760.) || size.height < px(350.)
}

pub fn content(footer: &crate::footer::Footer, cx: &App) -> impl IntoElement {
    use gpui_component::{
        Sizable,
        button::{Button, ButtonVariants},
        h_flex, v_flex,
    };
    v_flex()
        .size_full()
        .on_scroll_wheel(|event, _, cx| {
            let volume = cx.global::<crate::settings_store::SettingsStore>().volume();
            let dy = f32::from(event.delta.pixel_delta(px(20.)).y);
            if dy != 0. {
                crate::services::set_volume(cx, volume + dy.signum() * 0.02);
            }
        })
        .bg(crate::theme_colors::Colors::background(cx))
        .child(crate::window_title_bar::WindowTitleBar::new())
        .child(
            v_flex()
                .flex_1()
                .justify_center()
                .px_3()
                .gap_2()
                .child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .child(footer.now_playing.clone())
                        .child(
                            h_flex()
                                .gap_1()
                                .items_center()
                                .child(footer.prev_button.clone())
                                .child(footer.play_button.clone())
                                .child(footer.next_button.clone())
                                .child(
                                    Button::new("return-player")
                                        .small()
                                        .ghost()
                                        .label("Full")
                                        .tooltip("Full player · Ctrl+M")
                                        .on_click(|_, window, cx| toggle(window, cx)),
                                ),
                        ),
                )
                .child(footer.progress().clone()),
        )
}
