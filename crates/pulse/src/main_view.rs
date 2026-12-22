use std::time::Duration;

use gpui::prelude::FluentBuilder;
use gpui::{
    Anchor, Animation, AnimationExt as _, AnyElement, App, AppContext, Context, DispatchPhase,
    DragMoveEvent, Empty, Entity, EntityId, FocusHandle, Hsla, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Render,
    StatefulInteractiveElement, Styled, Subscription, Window, canvas, div, ease_out_quint, px, svg,
};
use gpui_component::{
    Icon, Sizable, Size, StyledExt,
    button::{Button, ButtonVariants},
    h_flex,
    input::{Input, InputEvent, InputState},
    popover::Popover,
    slider::{SliderEvent, SliderState},
    theme::ThemeRegistry,
    tooltip::Tooltip,
    v_flex,
};

use crate::acquire::{AcquireEvent, AcquirePanel, OpenAcquire};
use crate::audio_settings::AudioSettings;
use crate::command_palette::{
    CommandPalette, CommandPaletteEvent, PaletteAction, ToggleCommandPalette,
};
use crate::cover_backdrop::{self, CoverBackdrop};
use crate::cover_mode_view::CoverModeView;
use crate::cover_skin::CoverSkin;
use crate::cover_volume::CoverVolume;
use crate::footer::{Footer, ToggleLyricsEvent, ToggleQueueEvent};
use crate::keyboard_shortcuts::{
    CycleRepeat, ExitCoverMode, NextTrack, PlayNextHovered, PlayPause, PreviousTrack, SeekBackward,
    SeekForward, ToggleCoverMode, ToggleLyricsPanel, ToggleQueuePanel, ToggleShuffle, VolumeDown,
    VolumeUp,
};
use crate::library_service::LibraryEvent;
use crate::library_views::library_view::{LibraryRootTab, LibraryView, LibraryViewEvent};
use crate::localization::LangChanged;
use crate::localization::tr;
use crate::lyrics_view::LyricsView;
use crate::media_bridge::MediaBridge;
use crate::now_playing::{NavigateToAlbumRequested, NavigateToArtistRequested};
use crate::playlist_popup::PlaylistPopup;
use crate::queue_view::QueueView;
use crate::settings_store::{BlurBackground, FolderLayout, FolderSort, SettingsStore, ui_scale};
use crate::settings_view::SettingsSliders;
use crate::theme_colors::Colors;

const HEADER_HEIGHT: f32 = 44.;
const FOOTER_HEIGHT: f32 = 80.;
const QUEUE_WIDTH_DEFAULT: f32 = 360.;
const QUEUE_WIDTH_MIN: f32 = 280.;
const QUEUE_WIDTH_MAX: f32 = 560.;
const LYRICS_WIDTH_DEFAULT: f32 = 360.;
const LYRICS_WIDTH_MIN: f32 = 280.;
const LYRICS_WIDTH_MAX: f32 = 560.;
const QUEUE_ANIM: Duration = Duration::from_millis(200);
const PANEL_BORDER: f32 = 1.;

pub(crate) fn footer_height(cx: &App) -> f32 {
    FOOTER_HEIGHT * ui_scale(cx)
}

#[derive(Clone, Copy)]
struct TabColors {
    active_bg: Hsla,
    hover_bg: Hsla,
    primary: Hsla,
    foreground: Hsla,
}

#[derive(Clone)]
struct DragQueueResize(EntityId);

impl Render for DragQueueResize {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

#[derive(Clone)]
struct DragLyricsResize(EntityId);

impl Render for DragLyricsResize {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

pub struct MainView {
    audio_settings: Entity<AudioSettings>,
    library_view: Entity<LibraryView>,
    footer: Entity<Footer>,
    queue_view: Entity<QueueView>,
    lyrics_view: Entity<LyricsView>,
    playlist_popup: Entity<PlaylistPopup>,
    command_palette: Entity<CommandPalette>,
    _command_palette_subscription: Subscription,
    acquire_panel: Entity<AcquirePanel>,
    _acquire_subscription: Subscription,
    is_drilled_in: bool,
    /// The header sort menu, only present while a folder level is on screen.
    folder_sort_open: bool,
    current_tab: LibraryRootTab,
    show_settings: bool,
    sidebar: bool,
    cover_mode: bool,
    cover_mode_view: Entity<CoverModeView>,
    cover_backdrop: Entity<CoverBackdrop>,
    cover_volume: Entity<CoverVolume>,
    _cover_skin: Entity<CoverSkin>,
    show_queue: bool,
    queue_width: f32,
    queue_resize_origin: Option<(Pixels, f32)>,
    queue_closing: bool,
    _queue_close_task: Option<gpui::Task<()>>,
    show_lyrics: bool,
    lyrics_width: f32,
    lyrics_resize_origin: Option<(Pixels, f32)>,
    lyrics_closing: bool,
    _lyrics_close_task: Option<gpui::Task<()>>,
    _lyrics_slider: Entity<SliderState>,
    _lyrics_slider_observe: Subscription,
    _lyrics_slider_subscription: Subscription,
    _blur_intensity_slider: Entity<SliderState>,
    _blur_intensity_slider_observe: Subscription,
    _blur_intensity_slider_subscription: Subscription,
    _bass_strength_slider_observe: Subscription,
    _bass_strength_slider_subscription: Subscription,
    _bass_smoothing_slider_observe: Subscription,
    _bass_smoothing_slider_subscription: Subscription,
    _blur_interface_opacity_slider: Entity<SliderState>,
    _blur_interface_opacity_slider_observe: Subscription,
    _blur_interface_opacity_slider_subscription: Subscription,
    settings_pages: crate::settings_view::SettingsPages,
    search_input: Entity<InputState>,
    _remote_port_input: Entity<InputState>,
    _remote_port_subscription: Subscription,
    _window_width_input: Entity<InputState>,
    _window_height_input: Entity<InputState>,
    _window_width_subscription: Subscription,
    _window_height_subscription: Subscription,
    settings_page_ix: usize,
    settings_page_request: u64,
    settings_anchor: Option<gpui::SharedString>,
    _library_sources_observe: Subscription,
    _media_bridge: Entity<MediaBridge>,
    _library_subscription: Subscription,
    _scan_subscription: Subscription,
    _search_subscription: Subscription,
    _footer_subscription: Subscription,
    _footer_lyrics_subscription: Subscription,
    _footer_album_subscription: Subscription,
    _footer_artist_subscription: Subscription,
    _cover_album_subscription: Subscription,
    _cover_artist_subscription: Subscription,
    _cover_observe_subscription: Subscription,
    _cover_lyrics_toggle_subscription: Subscription,
    _cover_queue_toggle_subscription: Subscription,
    _cover_backdrop_observe: Subscription,
    _shuffle_subscription: gpui::Subscription,
    _theme_registry_subscription: gpui::Subscription,
    _settings_observer: gpui::Subscription,
    _lang_subscription: Subscription,
    _activation_subscription: gpui::Subscription,
    _updater_observe: gpui::Subscription,
    sleep_timer: Option<Entity<crate::sleep_timer::SleepTimer>>,
    scan_indicator: Entity<crate::library_scan_indicator::LibraryScanIndicator>,
    _sleep_timer_observe: Option<Subscription>,
    _sleep_timer_controls_observe: Subscription,
    focus_handle: FocusHandle,
}

impl MainView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let library_view = cx.new(|cx| LibraryView::new(window, cx));

        let library_subscription = cx.subscribe_in(
            &library_view,
            window,
            move |this: &mut MainView, _, event: &LibraryViewEvent, window, cx| match event {
                LibraryViewEvent::StateChanged => {
                    let view = this.library_view.read(cx);
                    this.is_drilled_in = view.is_drilled_in();
                    if let Some(tab) = view.current_tab() {
                        this.current_tab = tab;
                    }
                    let target = view.session_target();
                    let scroll = view.active_scroll(cx);
                    cx.global_mut::<SettingsStore>().scroll = scroll;
                    let session = &mut cx.global_mut::<SettingsStore>().settings.session;
                    session.tab = Some(this.current_tab);
                    session.target = target;
                    this.clear_search(window, cx);
                    cx.notify();
                }
                LibraryViewEvent::OpenLibrarySettings => {
                    this.open_settings(this.settings_pages.library, window, cx);
                }
            },
        );

        let search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr().search_placeholder.clone()));

        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);

        let search_subscription = cx.subscribe_in(&search_input, window, {
            let library_view = library_view.clone();
            move |this: &mut MainView, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => {
                    let query = this.search_input.read(cx).value().to_string();
                    cx.global_mut::<SettingsStore>().settings.session.filter=query.clone();
                    library_view.update(cx, |v, cx| v.apply_search(&query, cx));
                }
                InputEvent::Blur
                    // Only reclaim focus for keyboard shortcuts when nothing
                    // else took it; otherwise we'd steal focus from a popup or
                    // picker opened while the search box was focused.
                    if window.focused(cx).is_none() => {
                        this.focus_handle.focus(window, cx);
                    }
                _ => {}
            }
        });

        // The search placeholder is set imperatively on the input, so a
        // language change must re-set it (a plain repaint won't).
        let lang_event_bus = cx
            .global::<crate::services::Services>()
            .lang_event_bus
            .clone();
        let lang_subscription = cx.subscribe_in(
            &lang_event_bus,
            window,
            |this, _, _: &LangChanged, window, cx| {
                this.search_input.update(cx, |input, cx| {
                    input.set_placeholder(tr().search_placeholder.clone(), window, cx);
                });
            },
        );

        let saved_lyrics_size = cx.global::<SettingsStore>().lyrics_font_size();
        let lyrics_slider: Entity<SliderState> = cx.new(|_| {
            SliderState::new()
                .min(crate::settings_store::LYRICS_FONT_SIZE_MIN)
                .max(crate::settings_store::LYRICS_FONT_SIZE_MAX)
                .step(1.)
                .default_value(saved_lyrics_size)
        });
        let lyrics_slider_observe = cx.observe(&lyrics_slider, |_, _, cx| cx.notify());
        let lyrics_slider_subscription =
            cx.subscribe(&lyrics_slider, |this, _, event: &SliderEvent, cx| {
                let SliderEvent::Change(value) = event else {
                    return;
                };
                if let Err(e) = cx
                    .global_mut::<SettingsStore>()
                    .set_lyrics_font_size(value.start())
                {
                    crate::settings_store::notify_save_error(cx, e);
                }
                this.lyrics_view.update(cx, |_, cx| cx.notify());
            });

        let saved_blur_intensity = cx.global::<SettingsStore>().blur_intensity();
        let blur_intensity_slider: Entity<SliderState> = cx.new(|_| {
            SliderState::new()
                .min(crate::settings_store::BLUR_INTENSITY_MIN)
                .max(crate::settings_store::BLUR_INTENSITY_MAX)
                .step(1.)
                .default_value(saved_blur_intensity)
        });
        let blur_intensity_slider_observe =
            cx.observe(&blur_intensity_slider, |_, _, cx| cx.notify());
        let blur_intensity_slider_subscription =
            cx.subscribe(&blur_intensity_slider, |_, _, event: &SliderEvent, cx| {
                let SliderEvent::Change(value) = event else {
                    return;
                };
                if let Err(e) = cx
                    .global_mut::<SettingsStore>()
                    .set_blur_intensity(value.start())
                {
                    crate::settings_store::notify_save_error(cx, e);
                }
            });

        let saved_blur_interface_opacity = cx.global::<SettingsStore>().blur_interface_opacity();
        let blur_interface_opacity_slider: Entity<SliderState> = cx.new(|_| {
            SliderState::new()
                .min(crate::settings_store::BLUR_INTERFACE_OPACITY_MIN)
                .max(crate::settings_store::BLUR_INTERFACE_OPACITY_MAX)
                .step(1.)
                .default_value(saved_blur_interface_opacity)
        });
        let blur_interface_opacity_slider_observe =
            cx.observe(&blur_interface_opacity_slider, |_, _, cx| cx.notify());
        let blur_interface_opacity_slider_subscription = cx.subscribe(
            &blur_interface_opacity_slider,
            |_, _, event: &SliderEvent, cx| {
                let SliderEvent::Change(value) = event else {
                    return;
                };
                if let Err(e) = cx
                    .global_mut::<SettingsStore>()
                    .set_blur_interface_opacity(value.start())
                {
                    crate::settings_store::notify_save_error(cx, e);
                }
            },
        );

        let saved_bass_strength = cx.global::<SettingsStore>().bass_reaction().strength;
        let bass_strength_slider: Entity<SliderState> = cx.new(|_| {
            SliderState::new()
                .min(crate::settings_store::BASS_STRENGTH_MIN)
                .max(crate::settings_store::BASS_STRENGTH_MAX)
                .step(1.)
                .default_value(saved_bass_strength)
        });
        let bass_strength_slider_observe =
            cx.observe(&bass_strength_slider, |_, _, cx| cx.notify());
        let bass_strength_slider_subscription =
            cx.subscribe(&bass_strength_slider, |_, _, event: &SliderEvent, cx| {
                let SliderEvent::Change(value) = event else {
                    return;
                };
                let mut prefs = cx.global::<SettingsStore>().bass_reaction();
                prefs.strength = value.start();
                if let Err(e) = cx.global_mut::<SettingsStore>().set_bass_reaction(prefs) {
                    crate::settings_store::notify_save_error(cx, e);
                }
            });

        let saved_bass_smoothing = cx.global::<SettingsStore>().bass_reaction().smoothing;
        let bass_smoothing_slider: Entity<SliderState> = cx.new(|_| {
            SliderState::new()
                .min(crate::settings_store::BASS_SMOOTHING_MIN)
                .max(crate::settings_store::BASS_SMOOTHING_MAX)
                .step(0.05)
                .default_value(saved_bass_smoothing)
        });
        let bass_smoothing_slider_observe =
            cx.observe(&bass_smoothing_slider, |_, _, cx| cx.notify());
        let bass_smoothing_slider_subscription =
            cx.subscribe(&bass_smoothing_slider, |_, _, event: &SliderEvent, cx| {
                let SliderEvent::Change(value) = event else {
                    return;
                };
                let mut prefs = cx.global::<SettingsStore>().bass_reaction();
                prefs.smoothing = value.start();
                if let Err(e) = cx.global_mut::<SettingsStore>().set_bass_reaction(prefs) {
                    crate::settings_store::notify_save_error(cx, e);
                }
            });

        let remote_port_input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(cx.global::<SettingsStore>().remote_port().to_string())
                .validate(|s, _| s.parse::<u16>().is_ok())
        });
        let remote_port_subscription = cx.subscribe_in(
            &remote_port_input,
            window,
            |_, input, ev: &InputEvent, window, cx| {
                if !matches!(ev, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                    return;
                }
                let stored = cx.global::<SettingsStore>().remote_port();
                let raw = input.read(cx).value();
                match raw.trim().parse::<u16>() {
                    Ok(port) if port != 0 => {
                        if port != stored {
                            if let Err(e) = cx.global_mut::<SettingsStore>().set_remote_port(port) {
                                crate::settings_store::notify_save_error(cx, e);
                            } else {
                                crate::services::apply_remote_state(cx);
                            }
                        }
                    }
                    _ => {
                        input.update(cx, |s, cx| s.set_value(stored.to_string(), window, cx));
                    }
                }
            },
        );

        // Custom window size: two numeric inputs that write back on blur/enter,
        // clamped to the minimums and snapped to whole pixels.
        let (stored_width, stored_height) = {
            let store = cx.global::<SettingsStore>();
            store.custom_window_size()
        };
        let window_width_input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(format!("{stored_width:.0}"))
                .validate(|s, _| s.trim().parse::<f32>().is_ok())
        });
        let window_height_input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(format!("{stored_height:.0}"))
                .validate(|s, _| s.trim().parse::<f32>().is_ok())
        });
        let window_width_subscription = cx.subscribe_in(
            &window_width_input,
            window,
            |_, input, ev: &InputEvent, window, cx| {
                if !matches!(ev, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                    return;
                }
                let (_, other) = cx.global::<SettingsStore>().custom_window_size();
                let parsed = input.read(cx).value().trim().parse::<f32>();
                let saved = match parsed {
                    Ok(value) => cx
                        .global_mut::<SettingsStore>()
                        .set_custom_window_size(value, other),
                    // Unparseable text: put the stored value back.
                    Err(_) => Ok(()),
                };
                if let Err(e) = saved {
                    crate::settings_store::notify_save_error(cx, e);
                }
                let (width, _) = cx.global::<SettingsStore>().custom_window_size();
                input.update(cx, |s, cx| s.set_value(format!("{width:.0}"), window, cx));
            },
        );
        let window_height_subscription = cx.subscribe_in(
            &window_height_input,
            window,
            |_, input, ev: &InputEvent, window, cx| {
                if !matches!(ev, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                    return;
                }
                let (other, _) = cx.global::<SettingsStore>().custom_window_size();
                let parsed = input.read(cx).value().trim().parse::<f32>();
                let saved = match parsed {
                    Ok(value) => cx
                        .global_mut::<SettingsStore>()
                        .set_custom_window_size(other, value),
                    Err(_) => Ok(()),
                };
                if let Err(e) = saved {
                    crate::settings_store::notify_save_error(cx, e);
                }
                let (_, height) = cx.global::<SettingsStore>().custom_window_size();
                input.update(cx, |s, cx| s.set_value(format!("{height:.0}"), window, cx));
            },
        );
        let window_size_inputs = crate::settings_view::WindowSizeInputs {
            width: window_width_input.clone(),
            height: window_height_input.clone(),
        };

        let library_sources = cx.new(crate::library_sources::LibrarySources::new);
        let library_page = crate::settings_view::LibraryPage {
            sources: library_sources.clone(),
        };
        let library_sources_observe = cx.observe(&library_sources, |_, _, cx| cx.notify());

        let sleep_timer_controls =
            cx.new(|cx| crate::sleep_timer::controls::SleepTimerControls::new(window, cx));
        let sleep_timer_controls_observe =
            cx.observe(&sleep_timer_controls, |_, _, cx| cx.notify());

        let theme_registry_subscription = cx.observe_global::<ThemeRegistry>({
            let lyrics_slider = lyrics_slider.clone();
            let blur_intensity_slider = blur_intensity_slider.clone();
            let blur_interface_opacity_slider = blur_interface_opacity_slider.clone();
            let bass_strength_slider = bass_strength_slider.clone();
            let bass_smoothing_slider = bass_smoothing_slider.clone();
            let remote_port_input = remote_port_input.clone();
            let window_size_inputs = window_size_inputs.clone();
            let library_page = library_page.clone();
            let sleep_timer_controls = sleep_timer_controls.clone();
            move |this, cx| {
                this.settings_pages = crate::settings_view::build_settings_pages(
                    SettingsSliders {
                        lyrics: lyrics_slider.clone(),
                        blur_intensity: blur_intensity_slider.clone(),
                        blur_interface_opacity: blur_interface_opacity_slider.clone(),
                        bass_strength: bass_strength_slider.clone(),
                        bass_smoothing: bass_smoothing_slider.clone(),
                    },
                    remote_port_input.clone(),
                    window_size_inputs.clone(),
                    library_page.clone(),
                    sleep_timer_controls.clone(),
                    cx,
                );
                cx.notify();
            }
        });

        let settings_pages = crate::settings_view::build_settings_pages(
            SettingsSliders {
                lyrics: lyrics_slider.clone(),
                blur_intensity: blur_intensity_slider.clone(),
                blur_interface_opacity: blur_interface_opacity_slider.clone(),
                bass_strength: bass_strength_slider.clone(),
                bass_smoothing: bass_smoothing_slider.clone(),
            },
            remote_port_input.clone(),
            window_size_inputs.clone(),
            library_page.clone(),
            sleep_timer_controls.clone(),
            cx,
        );

        let footer = cx.new(|cx| Footer::new(window, cx));
        let footer_subscription = cx.subscribe(&footer, |this, _, event: &ToggleQueueEvent, cx| {
            this.set_queue_visible(event.show, cx);
        });
        let footer_lyrics_subscription =
            cx.subscribe(&footer, |this, _, event: &ToggleLyricsEvent, cx| {
                this.set_lyrics_visible(event.show, cx);
            });

        let cover_volume_source = footer.read(cx).volume().clone();
        let cover_volume = cx.new(|cx| CoverVolume::new(cover_volume_source, window, cx));

        let footer_album_subscription = cx.subscribe(&footer, {
            let library_view = library_view.clone();
            move |this, _, event: &NavigateToAlbumRequested, cx| {
                this.close_screens();
                this.set_cover_mode(false, cx);
                library_view.update(cx, |view, cx| {
                    view.navigate_to_album(event.album_id, cx);
                });
            }
        });

        let footer_artist_subscription = cx.subscribe(&footer, {
            let library_view = library_view.clone();
            move |this, _, event: &NavigateToArtistRequested, cx| {
                this.close_screens();
                this.set_cover_mode(false, cx);
                library_view.update(cx, |view, cx| {
                    view.navigate_to_artist(event.artist_id, event.track_id, cx);
                });
            }
        });

        let queue_view = cx.new(|cx| QueueView::new(window, cx));
        let lyrics_view = cx.new(|cx| LyricsView::new(window, cx));

        let cover_mode_view = cx.new(|cx| CoverModeView::new(cover_volume.clone(), window, cx));
        let cover_lyrics_toggle_subscription = cx.subscribe(
            &cover_mode_view,
            |this, _, event: &ToggleLyricsEvent, cx| {
                this.set_lyrics_panel(event.show, cx);
            },
        );
        let cover_queue_toggle_subscription =
            cx.subscribe(&cover_mode_view, |this, _, event: &ToggleQueueEvent, cx| {
                this.set_queue_panel(event.show, cx);
            });
        let cover_album_subscription = cx.subscribe(&cover_mode_view, {
            let library_view = library_view.clone();
            move |this: &mut MainView, _, event: &NavigateToAlbumRequested, cx| {
                this.set_cover_mode(false, cx);
                library_view.update(cx, |view, cx| {
                    view.navigate_to_album(event.album_id, cx);
                });
            }
        });
        let cover_artist_subscription = cx.subscribe(&cover_mode_view, {
            let library_view = library_view.clone();
            move |this: &mut MainView, _, event: &NavigateToArtistRequested, cx| {
                this.set_cover_mode(false, cx);
                library_view.update(cx, |view, cx| {
                    view.navigate_to_artist(event.artist_id, event.track_id, cx);
                });
            }
        });
        let cover_backdrop = cx.new(CoverBackdrop::new);
        let cover_backdrop_observe = cx.observe(&cover_backdrop, |_, _, cx| cx.notify());
        let cover_skin = cx.new(CoverSkin::new);

        let cover_observe_subscription = cx.observe(&cover_mode_view, |this, view, cx| {
            let hidden = !view.read(cx).controls_shown();
            if hidden {
                this.cover_volume.update(cx, |cv, cx| cv.collapse(cx));
            }
            cx.notify();
        });

        // ShuffleButton::on_click calls cx.notify() after reordering the queue.
        // Observe that entity so QueueView stays in sync with the shuffled order.
        let shuffle_button = footer.read(cx).shuffle_button.clone();
        let shuffle_subscription = cx.observe(&shuffle_button, {
            let queue_view = queue_view.clone();
            move |_, _, cx| {
                queue_view.update(cx, |qv, cx| qv.refresh_tracks(cx));
            }
        });

        let playlist_popup = cx.new(|cx| PlaylistPopup::new(window, cx));

        let command_palette = cx.new(|cx| CommandPalette::new(window, cx));
        let command_palette_subscription = cx.subscribe_in(
            &command_palette,
            window,
            |this, _, event: &CommandPaletteEvent, window, cx| {
                this.on_command_palette_event(event, window, cx);
            },
        );

        let acquire_panel = cx.new(|cx| AcquirePanel::new(window, cx));
        let acquire_subscription = cx.subscribe_in(
            &acquire_panel,
            window,
            |this, _, event: &AcquireEvent, window, cx| {
                if matches!(event, AcquireEvent::Closed) {
                    // Same reason as the palette: its input held focus, and
                    // leaving it there kills every global shortcut.
                    this.focus_handle.focus(window, cx);
                }
            },
        );

        let settings_observer = cx.observe_global::<SettingsStore>({
            let lyrics_slider = lyrics_slider.clone();
            let blur_intensity_slider = blur_intensity_slider.clone();
            let blur_interface_opacity_slider = blur_interface_opacity_slider.clone();
            let remote_port_input = remote_port_input.clone();
            let window_size_inputs = window_size_inputs.clone();
            let library_page = library_page.clone();
            let sleep_timer_controls = sleep_timer_controls.clone();
            move |this, cx| {
                let grouping = cx.global::<SettingsStore>().artists_grouping();
                cx.global::<crate::services::Services>()
                    .library
                    .set_artists_grouping(grouping);
                this.settings_pages = crate::settings_view::build_settings_pages(
                    SettingsSliders {
                        lyrics: lyrics_slider.clone(),
                        blur_intensity: blur_intensity_slider.clone(),
                        blur_interface_opacity: blur_interface_opacity_slider.clone(),
                        bass_strength: bass_strength_slider.clone(),
                        bass_smoothing: bass_smoothing_slider.clone(),
                    },
                    remote_port_input.clone(),
                    window_size_inputs.clone(),
                    library_page.clone(),
                    sleep_timer_controls.clone(),
                    cx,
                );
                cx.notify();
            }
        });

        let activation_subscription = cx.observe_window_activation(window, |_, window, cx| {
            if window.is_window_active() {
                let folders = cx
                    .global::<crate::settings_store::SettingsStore>()
                    .music_folders()
                    .to_vec();
                if !folders.is_empty() {
                    cx.global::<crate::services::Services>()
                        .library
                        .request_rescan(folders, false, false);
                }
            }
        });

        let library_event_bus = cx
            .global::<crate::services::Services>()
            .library_event_bus
            .clone();
        let scan_subscription = cx.subscribe(
            &library_event_bus,
            |this: &mut MainView, _, event: &LibraryEvent, cx| {
                if this.show_settings
                    && matches!(
                        event,
                        LibraryEvent::ScanStarted | LibraryEvent::ScanComplete
                    )
                {
                    cx.notify();
                }
            },
        );

        let sleep_timer = crate::sleep_timer::timer(cx);
        let sleep_timer_observe = sleep_timer
            .as_ref()
            .map(|timer| cx.observe(timer, |_, _, cx| cx.notify()));

        // The update row lives in the settings page, which is built once; this
        // is what makes its status line follow the download.
        let updater = cx.global::<crate::services::Services>().updater.clone();
        let updater_observe = cx.observe(&updater, |_, _, cx| cx.notify());

        let session = cx.global::<SettingsStore>().settings.session.clone();
        let startup_tab = {
            let settings = cx.global::<crate::settings_store::SettingsStore>();
            session
                .tab
                .filter(|tab| tab.is_available(settings))
                .unwrap_or_else(|| {
                    LibraryRootTab::resolve_startup(settings.startup_tab(), settings)
                })
        };
        // Pick the startup tab before the first render so the window never opens
        // on Albums and then jumps to the saved tab.
        library_view.update(cx, |view, cx| view.select_tab(startup_tab, window, cx));

        if let Some(target) = session.target
            && session.tab == Some(startup_tab)
        {
            library_view.update(cx, |view, cx| view.resume_target(target, window, cx));
        }
        let scroll = library_view.read(cx).active_scroll(cx);
        cx.global_mut::<SettingsStore>().scroll = scroll.clone();
        cx.observe_window_bounds(window, |_, window, cx| {
            if !crate::mini::compact(window) && !window.is_maximized() && !window.is_fullscreen() {
                let size = window.viewport_size();
                cx.global_mut::<SettingsStore>().settings.session.window =
                    Some((size.width.into(), size.height.into()));
            }
        })
        .detach();
        let mut main = Self {
            sidebar: session.sidebar,
            audio_settings: cx.new(|cx| AudioSettings::new(window, cx)),
            library_view,
            footer,
            queue_view,
            lyrics_view,
            playlist_popup,
            command_palette,
            _command_palette_subscription: command_palette_subscription,
            acquire_panel,
            _acquire_subscription: acquire_subscription,
            is_drilled_in: false,
            folder_sort_open: false,
            current_tab: startup_tab,
            show_settings: false,
            cover_mode: false,
            cover_mode_view,
            cover_backdrop,
            cover_volume,
            _cover_skin: cover_skin,
            show_queue: false,
            queue_width: QUEUE_WIDTH_DEFAULT,
            queue_resize_origin: None,
            queue_closing: false,
            _queue_close_task: None,
            show_lyrics: false,
            lyrics_width: LYRICS_WIDTH_DEFAULT,
            lyrics_resize_origin: None,
            lyrics_closing: false,
            _lyrics_close_task: None,
            _lyrics_slider: lyrics_slider,
            _lyrics_slider_observe: lyrics_slider_observe,
            _lyrics_slider_subscription: lyrics_slider_subscription,
            _blur_intensity_slider: blur_intensity_slider,
            _blur_intensity_slider_observe: blur_intensity_slider_observe,
            _blur_intensity_slider_subscription: blur_intensity_slider_subscription,
            _bass_strength_slider_observe: bass_strength_slider_observe,
            _bass_strength_slider_subscription: bass_strength_slider_subscription,
            _bass_smoothing_slider_observe: bass_smoothing_slider_observe,
            _bass_smoothing_slider_subscription: bass_smoothing_slider_subscription,
            _blur_interface_opacity_slider: blur_interface_opacity_slider,
            _blur_interface_opacity_slider_observe: blur_interface_opacity_slider_observe,
            _blur_interface_opacity_slider_subscription: blur_interface_opacity_slider_subscription,
            settings_pages,
            search_input,
            _remote_port_input: remote_port_input,
            _remote_port_subscription: remote_port_subscription,
            _window_width_input: window_width_input,
            _window_height_input: window_height_input,
            _window_width_subscription: window_width_subscription,
            _window_height_subscription: window_height_subscription,
            settings_page_ix: 0,
            settings_page_request: 0,
            settings_anchor: None,
            _library_sources_observe: library_sources_observe,
            _media_bridge: cx.new(|cx| MediaBridge::new(window, cx)),
            _library_subscription: library_subscription,
            _scan_subscription: scan_subscription,
            _search_subscription: search_subscription,
            _footer_subscription: footer_subscription,
            _footer_lyrics_subscription: footer_lyrics_subscription,
            _footer_album_subscription: footer_album_subscription,
            _footer_artist_subscription: footer_artist_subscription,
            _cover_album_subscription: cover_album_subscription,
            _cover_artist_subscription: cover_artist_subscription,
            _cover_observe_subscription: cover_observe_subscription,
            _cover_lyrics_toggle_subscription: cover_lyrics_toggle_subscription,
            _cover_queue_toggle_subscription: cover_queue_toggle_subscription,
            _cover_backdrop_observe: cover_backdrop_observe,
            _shuffle_subscription: shuffle_subscription,
            _theme_registry_subscription: theme_registry_subscription,
            _settings_observer: settings_observer,
            _lang_subscription: lang_subscription,
            _activation_subscription: activation_subscription,
            _updater_observe: updater_observe,
            sleep_timer,
            scan_indicator: crate::library_scan_indicator::indicator(cx),
            _sleep_timer_observe: sleep_timer_observe,
            _sleep_timer_controls_observe: sleep_timer_controls_observe,
            focus_handle,
        };
        main.set_cover_mode(session.cover, cx);
        main.set_lyrics_panel(session.lyrics, cx);
        main.set_queue_panel(session.queue, cx);
        if !session.filter.is_empty() {
            let search = main.search_input.clone();
            window.on_next_frame(move |window, cx| {
                search.update(cx, |s, cx| s.set_value(session.filter, window, cx))
            });
        }
        if let Some(scroll) = scroll
            && session.scroll_y < 0.
        {
            window.on_next_frame(move |window, _| {
                window.on_next_frame(move |window, _| {
                    scroll.set_offset(gpui::point(px(0.), px(session.scroll_y)));
                    window.refresh();
                })
            });
        }
        main
    }

    fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar = !self.sidebar;
        if self.sidebar {
            self.set_lyrics_panel(false, cx);
            self.set_queue_panel(false, cx);
        }
        cx.global_mut::<SettingsStore>().settings.session.sidebar = self.sidebar;
        cx.notify();
    }

    fn clear_search(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_input
            .update(cx, |s, cx| s.set_value("", window, cx));
        let library_view = self.library_view.clone();
        library_view.update(cx, |v, cx| v.apply_search("", cx));
        self.focus_handle.focus(window, cx);
    }

    fn on_seek_forward(&mut self, _: &SeekForward, _: &mut Window, cx: &mut Context<Self>) {
        self.footer.update(cx, |f, cx| {
            f.progress().update(cx, |p, cx| p.seek_step(1, cx));
        });
    }

    fn on_seek_backward(&mut self, _: &SeekBackward, _: &mut Window, cx: &mut Context<Self>) {
        self.footer.update(cx, |f, cx| {
            f.progress().update(cx, |p, cx| p.seek_step(-1, cx));
        });
    }

    fn on_next_track(&mut self, _: &NextTrack, _: &mut Window, cx: &mut Context<Self>) {
        crate::services::play_next(cx);
    }

    fn on_previous_track(&mut self, _: &PreviousTrack, _: &mut Window, cx: &mut Context<Self>) {
        crate::services::play_previous(cx);
    }

    fn on_volume_up(&mut self, _: &VolumeUp, _: &mut Window, cx: &mut Context<Self>) {
        self.footer.update(cx, |f, cx| {
            f.volume()
                .update(cx, |v, cx| v.nudge(crate::volume::VOLUME_STEP, cx));
        });
    }

    fn on_volume_down(&mut self, _: &VolumeDown, _: &mut Window, cx: &mut Context<Self>) {
        self.footer.update(cx, |f, cx| {
            f.volume()
                .update(cx, |v, cx| v.nudge(-crate::volume::VOLUME_STEP, cx));
        });
    }

    fn on_play_pause(&mut self, _: &PlayPause, _: &mut Window, cx: &mut Context<Self>) {
        crate::services::toggle_play_pause(cx);
    }

    fn open_settings(&mut self, page_ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.open_settings_at(page_ix, None, window, cx);
    }

    fn open_settings_at(
        &mut self,
        page_ix: usize,
        anchor: Option<gpui::SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.settings_anchor = anchor;
        self.leave_overlays(window, cx);
        self.show_settings = true;
        self.settings_page_ix = page_ix;
        self.settings_page_request += 1;
        cx.notify();
    }

    fn close_screens(&mut self) {
        self.show_settings = false;
    }

    fn leave_overlays(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clear_search(window, cx);
        self.set_cover_mode(false, cx);
        // A tab change is a change of context; the panel belongs to the one it
        // was opened from.
        if self.acquire_panel.read(cx).is_open() {
            self.acquire_panel.update(cx, |panel, cx| panel.close(cx));
        }
    }

    fn set_cover_mode(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.cover_mode == on {
            return;
        }
        self.cover_mode = on;
        cx.global_mut::<SettingsStore>().settings.session.cover = on;
        self.cover_mode_view
            .update(cx, |view, cx| view.set_active(on, cx));
        if !on {
            self.cover_volume.update(cx, |v, cx| v.collapse(cx));
        }
        cx.notify();
    }

    fn set_queue_visible(&mut self, show: bool, cx: &mut Context<Self>) {
        if self.show_queue == show {
            return;
        }
        self.show_queue = show;
        cx.global_mut::<SettingsStore>().settings.session.queue = show;
        self.queue_view.update(cx, |qv, _| qv.set_visible(show));
        if show {
            self.queue_closing = false;
            self._queue_close_task = None;
        } else {
            self.queue_closing = true;
            self._queue_close_task = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(QUEUE_ANIM).await;
                let _ = this.update(cx, |this, cx| {
                    this.queue_closing = false;
                    this._queue_close_task = None;
                    cx.notify();
                });
            }));
        }
        cx.notify();
    }

    /// Show or hide a side panel and move the footer's toggle with it. The
    /// footer owns the button state, so anything that opens a panel from
    /// outside it — the palette, a keyboard shortcut — has to keep the two in
    /// step, or the next click on the button does nothing.
    fn set_lyrics_panel(&mut self, show: bool, cx: &mut Context<Self>) {
        self.footer
            .update(cx, |footer, cx| footer.set_show_lyrics(show, cx));
        self.set_lyrics_visible(show, cx);
    }

    fn set_queue_panel(&mut self, show: bool, cx: &mut Context<Self>) {
        self.footer
            .update(cx, |footer, cx| footer.set_show_queue(show, cx));
        self.set_queue_visible(show, cx);
    }

    fn set_lyrics_visible(&mut self, show: bool, cx: &mut Context<Self>) {
        if self.show_lyrics == show {
            return;
        }
        self.show_lyrics = show;
        cx.global_mut::<SettingsStore>().settings.session.lyrics = show;
        self.lyrics_view
            .update(cx, |lv, cx| lv.set_visible(show, cx));
        if show {
            self.lyrics_closing = false;
            self._lyrics_close_task = None;
        } else {
            self.lyrics_closing = true;
            self._lyrics_close_task = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(QUEUE_ANIM).await;
                let _ = this.update(cx, |this, cx| {
                    this.lyrics_closing = false;
                    this._lyrics_close_task = None;
                    cx.notify();
                });
            }));
        }
        cx.notify();
    }

    fn on_open_online_settings(
        &mut self,
        _: &crate::settings_view::OpenOnlineSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_settings_at(self.settings_pages.online, None, window, cx);
    }

    /// `Q` on a hovered track row: queue it to play next, and say so. Falls back
    /// to nothing when the pointer is not over a row, which is the common case
    /// for a key press.
    fn on_play_next_hovered(
        &mut self,
        _: &PlayNextHovered,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let track = cx
            .global::<crate::services::Services>()
            .hovered_track
            .borrow()
            .clone();
        let Some(track) = track else {
            return;
        };
        if crate::track_list::play_tracks_next(vec![track.clone()], cx) > 0 {
            crate::track_list::toast_playing_next(window, &track.title, cx);
        }
        // Keep the global shortcuts alive: acting from the keyboard must never
        // leave the window without a focus target.
        self.focus_handle.focus(window, cx);
    }

    fn on_toggle_command_palette(
        &mut self,
        _: &ToggleCommandPalette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.command_palette
            .update(cx, |palette, cx| palette.toggle(window, cx));
        cx.notify();
    }

    /// The panel and the palette are both overlays with their own focus, so
    /// only one may be open: two stacked inputs would make Escape close the
    /// wrong one and leave the other holding focus.
    fn on_open_acquire(&mut self, _: &OpenAcquire, window: &mut Window, cx: &mut Context<Self>) {
        self.command_palette
            .update(cx, |palette, cx| palette.close(cx));
        self.acquire_panel
            .update(cx, |panel, cx| panel.toggle(window, cx));
        cx.notify();
    }

    /// The palette never touches the library view or the queue itself. It reports
    /// what the user picked and this decides what that means — which keeps all
    /// the app wiring in one place instead of smeared through the overlay.
    fn on_command_palette_event(
        &mut self,
        event: &CommandPaletteEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(
            event,
            CommandPaletteEvent::OpenAlbum(_)
                | CommandPaletteEvent::OpenArtist { .. }
                | CommandPaletteEvent::OpenPlaylist(_)
        ) {
            self.close_screens();
            self.leave_overlays(window, cx);
        }
        match event {
            // The palette had focus while it was open; hand it back, or Space and
            // the arrows stay dead until the window is clicked.
            CommandPaletteEvent::Closed => {
                self.focus_handle.focus(window, cx);
            }
            CommandPaletteEvent::PlayTrack { track_id, album_id } => {
                self.play_palette_track(*track_id, *album_id, window, cx);
            }
            CommandPaletteEvent::QueueTrack(id) => {
                if let Some(track) = cx
                    .global::<crate::services::Services>()
                    .library
                    .tracks_by_ids(&[*id])
                    .pop()
                {
                    let title = track.title.clone();
                    if crate::track_list::play_tracks_next(vec![std::rc::Rc::new(track)], cx) > 0 {
                        crate::track_list::toast_playing_next(window, &title, cx);
                    } else {
                        crate::error_bridge::push_background_error(
                            cx,
                            "Play next",
                            "Already queued or unavailable",
                        );
                    }
                }
            }
            CommandPaletteEvent::OpenAlbum(album_id) => {
                self.library_view
                    .update(cx, |view, cx| view.navigate_to_album(*album_id, cx));
            }
            CommandPaletteEvent::OpenArtist {
                artist_id,
                from_track,
            } => {
                self.library_view.update(cx, |view, cx| {
                    view.navigate_to_artist(*artist_id, *from_track, cx)
                });
            }
            CommandPaletteEvent::OpenPlaylist(id) => {
                self.library_view
                    .update(cx, |view, cx| view.navigate_to_playlist(*id, window, cx));
            }
            CommandPaletteEvent::RunAction(action) => match action {
                PaletteAction::ToggleQueue => self.set_queue_panel(!self.show_queue, cx),
                PaletteAction::ToggleLyrics => self.set_lyrics_panel(!self.show_lyrics, cx),
                PaletteAction::ToggleCoverMode => self.set_cover_mode(!self.cover_mode, cx),
                PaletteAction::OpenSettings => self.open_settings(0, window, cx),
                PaletteAction::Mini => crate::mini::toggle(window, cx),
                PaletteAction::Sidebar => self.toggle_sidebar(cx),
                PaletteAction::LibrarySettings => {
                    self.open_settings(self.settings_pages.library, window, cx)
                }
                PaletteAction::PlaybackSettings => {
                    self.open_settings(self.settings_pages.playback, window, cx)
                }
                PaletteAction::AdvancedSettings => {
                    self.open_settings(self.settings_pages.advanced, window, cx)
                }
                PaletteAction::RevealFile => {
                    let file = cx
                        .global::<crate::services::Services>()
                        .playback_queue
                        .borrow()
                        .current_track()
                        .and_then(|track| track.own_file().map(std::path::PathBuf::from));
                    if let Some(file) = file.and_then(|p| p.parent().map(std::path::Path::to_owned))
                    {
                        let _ = std::process::Command::new("xdg-open").arg(file).spawn();
                    }
                }
                PaletteAction::AcquireMusic => {
                    self.on_open_acquire(&OpenAcquire, window, cx);
                }
            },
        }
        cx.notify();
    }

    /// Play a track picked from the palette, with its album as the queue — the
    /// same context you get by clicking it in the album view. A track with no
    /// album, or one whose album has since gone, plays on its own rather than
    /// silently doing nothing.
    fn play_palette_track(
        &mut self,
        track_id: i64,
        album_id: Option<i64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let library = cx.global::<crate::services::Services>().library.clone();
        let album_tracks = album_id
            .map(|id| library.tracks_for_album(id))
            .unwrap_or_default();
        let (tracks, index) = match album_tracks.iter().position(|t| t.id == track_id) {
            Some(index) => (album_tracks, index),
            None => match library.tracks_by_ids(&[track_id]).pop() {
                Some(track) => (vec![track], 0),
                None => return,
            },
        };
        let tracks: Vec<std::rc::Rc<music_library::Track>> =
            tracks.into_iter().map(std::rc::Rc::new).collect();
        let source_name = album_id.and_then(|id| library.album_title(id));
        crate::track_list::play_replacing_queue(
            tracks,
            index,
            crate::playback_queue::QueueSource::Unknown,
            source_name.map(gpui::SharedString::from),
            window,
            cx,
        );
    }

    fn on_exit_cover_mode(
        &mut self,
        _: &ExitCoverMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.show_settings {
            self.close_screens();
            self.focus_handle.focus(window, cx);
            cx.notify();
        } else if self.folder_sort_open {
            self.folder_sort_open = false;
            cx.notify();
        } else if self.show_queue {
            self.set_queue_panel(false, cx);
        } else if self.show_lyrics {
            self.set_lyrics_panel(false, cx);
        } else if self.cover_mode {
            self.set_cover_mode(false, cx);
        } else {
            cx.propagate();
        }
    }

    /// `F` shows cover view, `F` again puts it away.
    ///
    /// Cover view only replaces what is drawn in the middle; the tab, the
    /// drilled-in level and the search stay alive underneath, so turning it off
    /// lands on the screen it was opened from rather than resetting to a root.
    fn on_toggle_cover_mode(
        &mut self,
        _: &ToggleCoverMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.cover_mode {
            self.set_cover_mode(false, cx);
            return;
        }
        // The search field is not rendered in cover view; if it held focus the
        // key handler would be left with nothing to dispatch to.
        self.focus_handle.focus(window, cx);
        self.set_cover_mode(true, cx);
    }

    /// `L` shows the lyrics panel, `L` again puts it away.
    ///
    /// Settings is a full screen with no side panel, so the key is a no-op
    /// there instead of opening something behind it.
    fn on_toggle_lyrics_panel(
        &mut self,
        _: &ToggleLyricsPanel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.show_settings {
            return;
        }
        self.set_lyrics_panel(!self.show_lyrics, cx);
        // Acting from the keyboard must never leave the window without a focus
        // target, or Space and the arrows go dead until it is clicked.
        self.focus_handle.focus(window, cx);
    }

    /// `P` shows the queue panel, `P` again puts it away. Same rules as `L`.
    fn on_toggle_queue_panel(
        &mut self,
        _: &ToggleQueuePanel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.show_settings {
            return;
        }
        self.set_queue_panel(!self.show_queue, cx);
        self.focus_handle.focus(window, cx);
    }

    /// `S` does what the shuffle button does: on, off, on.
    fn on_toggle_shuffle(
        &mut self,
        _: &ToggleShuffle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        crate::services::toggle_shuffle(cx);
        self.focus_handle.focus(window, cx);
    }

    /// `R` cycles repeat the way its button does: off, all, one, off.
    fn on_cycle_repeat(&mut self, _: &CycleRepeat, window: &mut Window, cx: &mut Context<Self>) {
        crate::services::cycle_repeat(cx);
        self.focus_handle.focus(window, cx);
    }
}

impl Render for MainView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if crate::mini::compact(window) {
            return div()
                .size_full()
                .key_context(crate::keyboard_shortcuts::CONTEXT)
                .track_focus(&self.focus_handle)
                .on_action(cx.listener(
                    |_, _: &crate::keyboard_shortcuts::ToggleMini, window, cx| {
                        crate::mini::toggle(window, cx)
                    },
                ))
                .on_action(cx.listener(Self::on_play_pause))
                .on_action(cx.listener(Self::on_previous_track))
                .on_action(cx.listener(Self::on_next_track))
                .on_action(cx.listener(Self::on_volume_up))
                .on_action(cx.listener(Self::on_volume_down))
                .on_action(cx.listener(Self::on_seek_backward))
                .on_action(cx.listener(Self::on_seek_forward))
                .child(crate::mini::content(self.footer.read(cx), cx))
                .into_any_element();
        }
        let entity_id = cx.entity_id();
        let show_settings = self.show_settings;
        let show_screen = show_settings;
        let has_back = show_screen || self.is_drilled_in;
        let is_folder_level = self.library_view.read(cx).is_folder_level();
        let is_folder_frame = self.library_view.read(cx).is_folder_frame();
        let folder_layout = cx.global::<SettingsStore>().folder_layout();
        // Leaving the level takes the menu with it; the flag would otherwise
        // reopen it the next time a folder is entered.
        if !is_folder_level {
            self.folder_sort_open = false;
        }
        let cover_mode = self.cover_mode;
        let active_tab = (!cover_mode).then_some(self.current_tab);
        if cover_mode {
            let (lyrics, queue) = (self.show_lyrics, self.show_queue);
            self.cover_mode_view
                .update(cx, |view, _| view.set_panels(lyrics, queue));
        }
        let (chrome_visible, controls_t) = {
            let view = self.cover_mode_view.read(cx);
            (view.chrome_visible(), view.controls_progress(cx))
        };

        let title_bar = Colors::title_bar(cx);
        let background = Colors::background(cx);
        let blur = cx.global::<SettingsStore>().blur_background();
        let backdrop = (!show_screen && (cover_mode || blur == BlurBackground::AllViews))
            .then(|| self.cover_backdrop.read(cx).frame())
            .flatten();
        let has_backdrop = backdrop.is_some();
        if backdrop.as_ref().is_some_and(|frame| frame.progress < 1.) {
            window.request_animation_frame();
        }
        let veil_content = has_backdrop && !cover_mode;
        cover_backdrop::set_active(
            backdrop
                .as_ref()
                .map_or(0., cover_backdrop::Backdrop::presence),
            cx,
        );
        let veil = cover_backdrop::veil_factor(cx);
        let title_bar_bg = cover_backdrop::chrome_bg(
            if cover_mode && !chrome_visible {
                background
            } else {
                title_bar
            },
            veil,
        );
        let bar_bg = cover_backdrop::chrome_bg(title_bar, veil);
        let panel_bg = cover_backdrop::panel_bg(background, veil);
        let muted = Colors::muted(cx);
        let foreground = Colors::foreground(cx);
        let tab_colors = TabColors {
            active_bg: cover_backdrop::inset_bg(Colors::secondary(cx), veil),
            hover_bg: cover_backdrop::inset_bg(muted, veil),
            primary: Colors::primary(cx),
            foreground,
        };

        let sleep_badge = self
            .sleep_timer
            .as_ref()
            .and_then(|timer| timer.read(cx).badge())
            .map(|label| sleep_timer_badge(label, muted, cx));

        let settings = cx.global::<SettingsStore>();
        let albums_enabled = settings.albums_enabled();
        let artists_enabled = settings.artists_enabled();
        let playlists_enabled = settings.playlists_enabled();
        let rewind_enabled = settings.rewind_enabled();
        let folders_enabled = settings.folders_enabled();
        let scale = settings.font_scale().ui_scale();

        let sidebar = self.sidebar
            && !show_screen
            && (window.viewport_size().width >= px(1200.) || !self.show_queue && !self.show_lyrics);
        let failed = settings.save_failure.clone();
        let left_group = div()
            .flex_1()
            .flex()
            .items_center()
            .h_full()
            .gap_1()
            .when(!show_screen, |d| {
                d.child(
                    Button::new("sidebar-toggle")
                        .small()
                        .ghost()
                        .label("Library")
                        .tooltip("Toggle library · Ctrl+B")
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_sidebar(cx))),
                )
            })
            .when(has_back, |d| {
                d.child(back_button(foreground, muted, scale, cx))
                    .when(is_folder_level && !show_screen, |d| {
                        d.child(folder_sort_button(self.folder_sort_open, scale, cx))
                    })
            })
            .when(
                !has_back && !sidebar && window.viewport_size().width >= px(960.),
                |d| {
                    d.when(albums_enabled, |d| {
                        d.child(tab_icon_button(
                            "tab_albums",
                            "icons/s1-albums.svg",
                            active_tab == Some(LibraryRootTab::Albums),
                            LibraryRootTab::Albums,
                            tab_colors,
                            scale,
                            cx,
                        ))
                    })
                    .when(artists_enabled, |d| {
                        d.child(tab_icon_button(
                            "tab_artists",
                            "icons/s1-artists.svg",
                            active_tab == Some(LibraryRootTab::Artists),
                            LibraryRootTab::Artists,
                            tab_colors,
                            scale,
                            cx,
                        ))
                    })
                    .child(tab_icon_button(
                        "tab_all_tracks",
                        "icons/s1-tracks.svg",
                        active_tab == Some(LibraryRootTab::AllTracks),
                        LibraryRootTab::AllTracks,
                        tab_colors,
                        scale,
                        cx,
                    ))
                    .when(folders_enabled, |d| {
                        d.child(tab_icon_button(
                            "tab_folders",
                            "icons/s1-folder.svg",
                            active_tab == Some(LibraryRootTab::Folders),
                            LibraryRootTab::Folders,
                            tab_colors,
                            scale,
                            cx,
                        ))
                    })
                    .when(playlists_enabled, |d| {
                        d.child(tab_icon_button(
                            "tab_playlists",
                            "icons/s1-playlists.svg",
                            active_tab == Some(LibraryRootTab::Playlists),
                            LibraryRootTab::Playlists,
                            tab_colors,
                            scale,
                            cx,
                        ))
                    })
                    .when(rewind_enabled, |d| {
                        d.child(tab_icon_button(
                            "tab_rewind",
                            "icons/s1-rewind.svg",
                            active_tab == Some(LibraryRootTab::Rewind),
                            LibraryRootTab::Rewind,
                            tab_colors,
                            scale,
                            cx,
                        ))
                    })
                    .child(cover_mode_button(cover_mode, tab_colors, scale, cx))
                },
            )
            // The folder tab's own view options. At the roots level there is no
            // Back button to sit beside, so this follows the tabs instead; at a
            // folder level it lands next to the sort control.
            .when(is_folder_frame && !show_screen && !cover_mode, |d| {
                d.child(folder_layout_button(folder_layout, scale, cx))
            });

        let right_group = div()
            .flex_1()
            .flex()
            .items_center()
            .justify_end()
            .gap_2()
            .h_full()
            .when(!show_screen, |d| {
                d.child(
                    Button::new("mini-player")
                        .small()
                        .ghost()
                        .label("Mini")
                        .tooltip("Mini player · Ctrl+M")
                        .on_click(|_, window, cx| crate::mini::toggle(window, cx)),
                )
            })
            .when(!show_screen, |d| d.child(settings_gear_button(scale, cx)))
            .child(self.audio_settings.clone());

        div()
            .id("main_view")
            .v_flex()
            .size_full()
            .relative()
            .overflow_hidden()
            .on_drag_move(
                cx.listener(move |this, e: &DragMoveEvent<DragQueueResize>, _, cx| {
                    if e.drag(cx).0 != entity_id {
                        return;
                    }
                    let Some((start_x, start_width)) = this.queue_resize_origin else {
                        return;
                    };
                    let delta = (start_x - e.event.position.x) / px(1.);
                    let new_width = (start_width + delta).clamp(QUEUE_WIDTH_MIN, QUEUE_WIDTH_MAX);
                    if (this.queue_width - new_width).abs() > 0.5 {
                        this.queue_width = new_width;
                        cx.notify();
                    }
                }),
            )
            .on_drag_move(
                cx.listener(move |this, e: &DragMoveEvent<DragLyricsResize>, _, cx| {
                    if e.drag(cx).0 != entity_id {
                        return;
                    }
                    let Some((start_x, start_width)) = this.lyrics_resize_origin else {
                        return;
                    };
                    let delta = (start_x - e.event.position.x) / px(1.);
                    let new_width = (start_width + delta).clamp(LYRICS_WIDTH_MIN, LYRICS_WIDTH_MAX);
                    if (this.lyrics_width - new_width).abs() > 0.5 {
                        this.lyrics_width = new_width;
                        cx.notify();
                    }
                }),
            )
            .when(cover_mode, |d| {
                d.on_mouse_move(cx.listener(|this, _: &MouseMoveEvent, _, cx| {
                    this.cover_mode_view
                        .update(cx, |view, cx| view.handle_mouse_move(cx));
                }))
            })
            .when(has_backdrop, |d| d.bg(background))
            .when_some(backdrop, |d, frame| {
                d.child(cover_backdrop::layers(frame, background))
            })
            .child(
                crate::window_title_bar::WindowTitleBar::new()
                    .bg(title_bar_bg)
                    .center(sleep_badge)
                    .corner(Some(self.scan_indicator.clone().into_any_element())),
            )
            .child({
                let header_bar = div()
                    .w_full()
                    .flex_shrink_0()
                    .h(px(HEADER_HEIGHT * scale))
                    .flex()
                    .items_center()
                    .pl_2()
                    .pr_2()
                    .bg(bar_bg)
                    .child(left_group)
                    .when(cover_mode && !show_screen, |d| {
                        d.child(
                            Button::new("global-search")
                                .small()
                                .ghost()
                                .label("Search music   Ctrl+K")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.command_palette.update(cx, |p, cx| p.open(window, cx))
                                })),
                        )
                    })
                    .when(!show_screen && !cover_mode, |d| {
                        d.child(
                            div().w(px(260.)).child(
                                Input::new(&self.search_input)
                                    .with_size(Size::Medium)
                                    .focus_bordered(false)
                                    .rounded_full()
                                    .bg(cover_backdrop::field_bg(title_bar, veil)),
                            ),
                        )
                    })
                    .child(right_group);

                let middle = div()
                    .flex_1()
                    .overflow_hidden()
                    .flex()
                    .when(!has_backdrop, |d| d.bg(background))
                    .when(veil_content, |d| d.bg(panel_bg))
                    .when(sidebar, |d| {
                        let mut nav = v_flex()
                            .id("library-sidebar")
                            .overflow_y_scroll()
                            .flex_shrink_0()
                            .w(gpui::rems(11.))
                            .gap(ui_components::tokens::SPACE_XS)
                            .p_2()
                            .bg(Colors::group_box(cx));
                        for (id, tab) in [
                            ("Albums", LibraryRootTab::Albums),
                            ("Artists", LibraryRootTab::Artists),
                            ("All tracks", LibraryRootTab::AllTracks),
                            ("Folders", LibraryRootTab::Folders),
                            ("Playlists", LibraryRootTab::Playlists),
                            ("Rewind", LibraryRootTab::Rewind),
                        ] {
                            if !tab.is_available(cx.global::<SettingsStore>()) {
                                continue;
                            }
                            nav = nav.child(
                                Button::new(id)
                                    .ghost()
                                    .w_full()
                                    .justify_start()
                                    .label(id)
                                    .when(active_tab == Some(tab), |b| {
                                        b.bg(Colors::list_active(cx))
                                    })
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.leave_overlays(window, cx);
                                        this.library_view
                                            .update(cx, |v, cx| v.select_tab(tab, window, cx));
                                    })),
                            );
                        }
                        nav = nav.child(
                            Button::new("now-playing")
                                .ghost()
                                .label("Now playing")
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.set_cover_mode(true, cx)),
                                ),
                        );
                        nav = nav.child(
                            div()
                                .px_2()
                                .pt_3()
                                .text_xs()
                                .text_color(muted)
                                .child("Discover"),
                        );
                        let mut filters = vec![
                            ("Recently added", "is:new"),
                            ("Recently played", "is:recent"),
                            ("Most played", "is:popular"),
                            ("Unplayed", "is:unplayed"),
                            ("Rediscover", "is:forgotten"),
                        ];
                        for saved in &cx.global::<SettingsStore>().settings.session.smart {
                            filters.push((saved, saved));
                        }
                        for (i, (name, rule)) in filters.iter().enumerate() {
                            let query = rule.to_string();
                            nav = nav.child(
                                Button::new(("discover", i))
                                    .small()
                                    .ghost()
                                    .w_full()
                                    .justify_start()
                                    .label(name.to_string())
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.command_palette.update(cx, |p, cx| {
                                            p.open_query(query.clone(), window, cx)
                                        });
                                    })),
                            );
                        }
                        d.child(nav)
                    })
                    .child(
                        div()
                            .flex_1()
                            .overflow_hidden()
                            .when(!cover_mode, |d| d.ml_4())
                            .when(!cover_mode && !self.show_queue && !self.show_lyrics, |d| {
                                d.mr_4()
                            })
                            .child(if cover_mode {
                                crate::animations::rise_in(
                                    crate::animations::AnimationKind::CoverMode,
                                    ("cover-fade", current_track_key(cx)),
                                    div().size_full().child(self.cover_mode_view.clone()),
                                    10.0,
                                    cx,
                                )
                            } else if show_settings {
                                // Our own tab-based settings widget (ui_components) owns
                                // its scroll + active-tab state; it just needs a
                                // definite-size parent, which `flex_1` provides here.
                                crate::animations::rise_in(
                                    crate::animations::AnimationKind::SettingsOpen,
                                    ("settings-open", self.settings_page_request),
                                    div()
                                        .size_full()
                                        .child(crate::settings_view::settings_widget(
                                            self.settings_pages.pages.clone(),
                                            self.settings_page_ix,
                                            self.settings_anchor.clone(),
                                            self.settings_page_request,
                                        )),
                                    8.0,
                                    cx,
                                )
                            } else {
                                self.library_view.clone().into_any_element()
                            })
                            .when(cover_mode && (chrome_visible || controls_t > 0.), |d| {
                                d.relative().child(
                                    div()
                                        .absolute()
                                        .top_0()
                                        .left_0()
                                        .size_full()
                                        .when(!chrome_visible, |d| d.opacity(controls_t))
                                        .child(cover_chrome_button(chrome_visible, tab_colors, cx)),
                                )
                            }),
                    )
                    .when(self.show_lyrics || self.lyrics_closing, |d| {
                        let lyrics_width = self.lyrics_width;
                        let closing = self.lyrics_closing;
                        d.child(
                            div()
                                .flex_shrink_0()
                                .border_l(px(PANEL_BORDER))
                                .border_color(Colors::border(cx))
                                .relative()
                                .when(!veil_content, |d| d.bg(panel_bg))
                                .child(
                                    div().size_full().overflow_hidden().child(
                                        div()
                                            .h_full()
                                            .flex_shrink_0()
                                            .w(px(lyrics_width - PANEL_BORDER))
                                            .child(self.lyrics_view.clone()),
                                    ),
                                )
                                .child(
                                    div()
                                        .id("lyrics_resize_handle")
                                        .absolute()
                                        .left(px(-3.))
                                        .top(px(0.))
                                        .h_full()
                                        .w(px(6.))
                                        .cursor(gpui::CursorStyle::ResizeLeftRight)
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, e: &MouseDownEvent, _, _| {
                                                this.lyrics_resize_origin =
                                                    Some((e.position.x, this.lyrics_width));
                                            }),
                                        )
                                        .on_drag(DragLyricsResize(entity_id), |drag, _, _, cx| {
                                            cx.new(|_| drag.clone())
                                        }),
                                )
                                .with_animation(
                                    if closing {
                                        "lyrics-slide-out"
                                    } else {
                                        "lyrics-slide-in"
                                    },
                                    Animation::new(crate::animations::panel_slide(cx))
                                        .with_easing(ease_out_quint()),
                                    move |this, delta| {
                                        let factor = if closing { 1.0 - delta } else { delta };
                                        this.w(px(lyrics_width * factor))
                                    },
                                ),
                        )
                    })
                    .when(self.show_queue || self.queue_closing, |d| {
                        let queue_width = self.queue_width;
                        let closing = self.queue_closing;
                        d.child(
                            div()
                                .flex_shrink_0()
                                .border_l(px(PANEL_BORDER))
                                .border_color(Colors::border(cx))
                                .relative()
                                .when(!veil_content, |d| d.bg(panel_bg))
                                .child(
                                    div().size_full().overflow_hidden().child(
                                        div()
                                            .h_full()
                                            .flex_shrink_0()
                                            .w(px(queue_width - PANEL_BORDER))
                                            .child(self.queue_view.clone()),
                                    ),
                                )
                                .child(
                                    div()
                                        .id("queue_resize_handle")
                                        .absolute()
                                        .left(px(-3.))
                                        .top(px(0.))
                                        .h_full()
                                        .w(px(6.))
                                        .cursor(gpui::CursorStyle::ResizeLeftRight)
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, e: &MouseDownEvent, _, _| {
                                                this.queue_resize_origin =
                                                    Some((e.position.x, this.queue_width));
                                            }),
                                        )
                                        .on_drag(DragQueueResize(entity_id), |drag, _, _, cx| {
                                            cx.new(|_| drag.clone())
                                        }),
                                )
                                .with_animation(
                                    if closing {
                                        "queue-slide-out"
                                    } else {
                                        "queue-slide-in"
                                    },
                                    Animation::new(crate::animations::panel_slide(cx))
                                        .with_easing(ease_out_quint()),
                                    move |this, delta| {
                                        let factor = if closing { 1.0 - delta } else { delta };
                                        this.w(px(queue_width * factor))
                                    },
                                ),
                        )
                    });

                let footer_bar = div()
                    .w_full()
                    .flex_shrink_0()
                    .h(px(footer_height(cx)))
                    .bg(bar_bg)
                    .child(self.footer.clone());

                let show_chrome = !cover_mode || chrome_visible;

                div()
                    .id("main_content")
                    .v_flex()
                    .flex_1()
                    .overflow_hidden()
                    .key_context(crate::keyboard_shortcuts::CONTEXT)
                    .track_focus(&self.focus_handle)
                    .on_action(cx.listener(
                        |this, _: &crate::keyboard_shortcuts::ToggleSidebar, _, cx| {
                            this.toggle_sidebar(cx)
                        },
                    ))
                    .on_action(cx.listener(
                        |_, _: &crate::keyboard_shortcuts::ToggleMini, window, cx| {
                            crate::mini::toggle(window, cx)
                        },
                    ))
                    .on_action(
                        cx.listener(|_, _: &crate::keyboard_shortcuts::UndoQueue, _, cx| {
                            crate::services::undo_queue(cx)
                        }),
                    )
                    .on_action(cx.listener(Self::on_seek_forward))
                    .on_action(cx.listener(Self::on_seek_backward))
                    .on_action(cx.listener(Self::on_next_track))
                    .on_action(cx.listener(Self::on_previous_track))
                    .on_action(cx.listener(Self::on_volume_up))
                    .on_action(cx.listener(Self::on_volume_down))
                    .on_action(cx.listener(Self::on_play_pause))
                    .on_action(cx.listener(Self::on_exit_cover_mode))
                    .on_action(cx.listener(Self::on_toggle_cover_mode))
                    .on_action(cx.listener(Self::on_toggle_lyrics_panel))
                    .on_action(cx.listener(Self::on_toggle_queue_panel))
                    .on_action(cx.listener(Self::on_toggle_shuffle))
                    .on_action(cx.listener(Self::on_cycle_repeat))
                    .on_action(cx.listener(Self::on_open_online_settings))
                    .on_action(cx.listener(Self::on_toggle_command_palette))
                    .on_action(cx.listener(Self::on_open_acquire))
                    .on_action(cx.listener(Self::on_play_next_hovered))
                    .when(show_chrome, |d| d.child(header_bar))
                    .when_some(failed, |d, error| {
                        d.child(
                            h_flex()
                                .px_3()
                                .gap_2()
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(Colors::danger(cx))
                                        .child(format!("Settings not saved: {error}")),
                                )
                                .child(Button::new("retry-save").small().label("Retry").on_click(
                                    |_, _, cx| {
                                        if let Err(err) = cx.global::<SettingsStore>().save() {
                                            crate::settings_store::notify_save_error(cx, err);
                                        }
                                    },
                                )),
                        )
                    })
                    .child(middle)
                    .when(show_chrome, |d| {
                        d.child(crate::animations::fade_in(
                            crate::animations::AnimationKind::TrackChange,
                            ("footer-fade", current_track_key(cx)),
                            footer_bar,
                            cx,
                        ))
                    })
            })
            .child({
                let entity = cx.entity();
                canvas(
                    |_, _, _| {},
                    move |_, _, window, _| {
                        window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
                            if phase != DispatchPhase::Capture {
                                return;
                            }
                            if e.button != MouseButton::Left {
                                return;
                            }
                            entity.update(cx, |this, _| {
                                this.queue_resize_origin = None;
                                this.lyrics_resize_origin = None;
                            });
                        });
                    },
                )
                .absolute()
                .size_full()
            })
            .child(self.playlist_popup.clone())
            .child(self.command_palette.clone())
            .child(self.acquire_panel.clone())
            .into_any_element()
    }
}

/// The orders the folder browser offers, in menu order.
const FOLDER_SORT_OPTIONS: [FolderSort; 4] = [
    FolderSort::Name,
    FolderSort::NameDesc,
    FolderSort::Tracks,
    FolderSort::TracksDesc,
];

fn folder_sort_label(sort: FolderSort) -> gpui::SharedString {
    match sort {
        FolderSort::Name => tr().sort_name_asc.clone(),
        FolderSort::NameDesc => tr().sort_name_desc.clone(),
        FolderSort::Tracks => tr().sort_tracks_asc.clone(),
        FolderSort::TracksDesc => tr().sort_tracks_desc.clone(),
    }
}

/// Sort control for the folder browser, shown next to Back while a folder level
/// is on screen.
///
/// It is a popover rather than a row of buttons because the list is short but
/// would not fit the header at the small font scale, and the device picker next
/// to it already establishes this shape: round ghost trigger, popover under it,
/// one check mark on the current choice.
fn folder_sort_button(open: bool, scale: f32, cx: &mut Context<MainView>) -> impl IntoElement {
    let view = cx.entity().clone();
    let view_for_open = view.clone();
    Popover::new("folder-sort-popover")
        .anchor(Anchor::TopLeft)
        .appearance(false)
        .open(open)
        .on_open_change(move |is_open, _, app_cx| {
            let is_open = *is_open;
            view_for_open.update(app_cx, |this, cx| {
                if this.folder_sort_open != is_open {
                    this.folder_sort_open = is_open;
                    cx.notify();
                }
            });
        })
        .trigger(
            Button::new("folder-sort-trigger")
                .ghost()
                .compact()
                .rounded_full()
                .w(px(40. * scale))
                .h(px(40. * scale))
                .icon(Icon::default().path("icons/sort.svg").size(px(20. * scale)))
                .tooltip(tr().sort_folders.clone()),
        )
        .content(move |_state, _window, pop_cx| {
            let current = pop_cx.global::<SettingsStore>().folder_sort();
            let muted = Colors::muted(pop_cx);
            let rows: Vec<AnyElement> = FOLDER_SORT_OPTIONS
                .into_iter()
                .map(|sort| {
                    let view_row = view.clone();
                    let selected = sort == current;
                    h_flex()
                        .id(("folder-sort-row", sort as usize))
                        .cursor_pointer()
                        .px_1()
                        .py_1()
                        .rounded(px(4.))
                        .hover(move |style| style.bg(muted))
                        .gap_1()
                        .when(selected, |el| {
                            el.child(Icon::default().path("icons/check.svg").size(px(14.)))
                        })
                        .child(div().text_sm().child(folder_sort_label(sort)))
                        .on_click(move |_, _, app_cx| {
                            view_row.update(app_cx, |this, cx| {
                                if let Err(e) =
                                    cx.global_mut::<SettingsStore>().set_folder_sort(sort)
                                {
                                    log::warn!("Failed to save folder sort: {}", e);
                                }
                                // Picking a row ends the choice; leaving the menu
                                // open over the list it just reordered reads as if
                                // nothing happened.
                                this.folder_sort_open = false;
                                cx.notify();
                            });
                        })
                        .into_any_element()
                })
                .collect();
            v_flex()
                .id("folder-sort-popup")
                // Solid, not veiled. Every other popover lets the blurred
                // backdrop through so it reads as part of the window, but this
                // one floats over the library and its rows are the whole point:
                // a 15% transparent menu over a busy cover is unreadable.
                .bg(Colors::popover(pop_cx))
                .border_1()
                .border_color(Colors::border(pop_cx))
                .rounded(px(6.))
                .shadow_md()
                .p_2()
                .occlude()
                .gap_1()
                .min_w(px(180.))
                .children(rows)
        })
}

/// Switch the folder tab between rows and tiles.
///
/// One button, not a two-option group: it is a view toggle, and the icon shows
/// what pressing it gives you rather than what is on screen now.
fn folder_layout_button(
    layout: FolderLayout,
    scale: f32,
    cx: &mut Context<MainView>,
) -> impl IntoElement {
    let next = match layout {
        FolderLayout::List => FolderLayout::Grid,
        FolderLayout::Grid => FolderLayout::List,
    };
    let (icon, label) = match layout {
        FolderLayout::List => ("icons/grid.svg", tr().folder_layout_show_grid.clone()),
        FolderLayout::Grid => ("icons/list.svg", tr().folder_layout_show_list.clone()),
    };
    Button::new("folder-layout-toggle")
        .ghost()
        .compact()
        .rounded_full()
        .w(px(40. * scale))
        .h(px(40. * scale))
        .icon(Icon::default().path(icon).size(px(20. * scale)))
        .tooltip(label)
        .on_click(cx.listener(move |_, _, _, cx| {
            if let Err(e) = cx.global_mut::<SettingsStore>().set_folder_layout(next) {
                log::warn!("Failed to save folder layout: {}", e);
            }
        }))
}

fn settings_gear_button(scale: f32, cx: &mut Context<MainView>) -> impl IntoElement {
    Button::new("settings_button")
        .ghost()
        .compact()
        .rounded_full()
        .w(px(40. * scale))
        .h(px(40. * scale))
        .icon(
            Icon::default()
                .path("icons/settings.svg")
                .size(px(20. * scale)),
        )
        .tooltip(tr().settings.clone())
        .on_click(cx.listener(|this, _, window, cx| this.open_settings(0, window, cx)))
}

fn sleep_timer_badge(
    label: gpui::SharedString,
    hover_bg: Hsla,
    cx: &mut Context<MainView>,
) -> gpui::AnyElement {
    let color = Colors::muted_foreground(cx);
    div()
        .id("sleep_timer_badge")
        .occlude()
        .flex()
        .items_center()
        .gap_1()
        .h(px(22.))
        .px_2()
        .rounded_full()
        .text_xs()
        .text_color(color)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        })
        .on_click(cx.listener(|this, _, window, cx| {
            cx.stop_propagation();
            this.open_settings_at(
                this.settings_page_ix,
                Some(crate::sleep_timer::settings::SETTINGS_ANCHOR.into()),
                window,
                cx,
            );
        }))
        .child(svg().path("icons/moon.svg").size(px(12.)).text_color(color))
        .child(label)
        .into_any_element()
}

fn back_button(
    fg: Hsla,
    hover_bg: Hsla,
    scale: f32,
    cx: &mut Context<MainView>,
) -> impl IntoElement {
    div()
        .id("back_button")
        .focusable()
        .tab_stop(true)
        .role(gpui::Role::Button)
        .aria_label("Back")
        .focus_visible(|s| s.border_1().border_color(Colors::primary(cx)))
        .size(px(36. * scale))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .hover(move |style| style.bg(hover_bg))
        .on_click(cx.listener(|this, _, window, cx| {
            this.leave_overlays(window, cx);
            if this.show_settings {
                this.close_screens();
                cx.notify();
            } else {
                this.library_view.update(cx, |view, cx| view.go_back(cx));
            }
        }))
        .child(
            svg()
                .path("icons/back.svg")
                .size(px(22. * scale))
                .text_color(fg),
        )
}

fn tab_icon_button(
    id: &'static str,
    icon_path: &'static str,
    active: bool,
    tab: LibraryRootTab,
    colors: TabColors,
    scale: f32,
    cx: &mut Context<MainView>,
) -> impl IntoElement {
    let fg = if active {
        colors.primary
    } else {
        colors.foreground
    };
    let active_bg = colors.active_bg;
    let hover_bg = colors.hover_bg;

    div()
        .id(id)
        .focusable()
        .tab_stop(true)
        .role(gpui::Role::Button)
        .aria_label(format!("{tab:?}"))
        .aria_toggled(if active {
            gpui::Toggled::True
        } else {
            gpui::Toggled::False
        })
        .focus_visible(|s| s.border_1().border_color(Colors::primary(cx)))
        .size(px(36. * scale))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .when(active, move |d| d.bg(active_bg))
        .hover(move |s| s.bg(hover_bg))
        .on_click(cx.listener(move |this, _, window, cx| {
            this.leave_overlays(window, cx);
            this.library_view
                .update(cx, |view, cx| view.select_tab(tab, window, cx));
            cx.notify();
        }))
        .child(svg().path(icon_path).size(px(20. * scale)).text_color(fg))
}

fn cover_chrome_button(
    chrome_visible: bool,
    colors: TabColors,
    cx: &mut Context<MainView>,
) -> impl IntoElement {
    let icon = if chrome_visible {
        "icons/s1-expand.svg"
    } else {
        "icons/s1-collapse.svg"
    };
    let fg = colors.foreground;
    let hover_bg = colors.hover_bg;

    div()
        .id("cover_chrome_toggle")
        .focusable()
        .tab_stop(true)
        .role(gpui::Role::Button)
        .aria_label(tr().full_screen.clone())
        .focus_visible(|s| s.border_1().border_color(Colors::primary(cx)))
        .absolute()
        .top(px(12.))
        .left(px(12.))
        .size(px(36.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .tooltip(|window, cx| Tooltip::new(tr().full_screen.clone()).build(window, cx))
        .hover(move |s| s.bg(hover_bg))
        .on_click(cx.listener(|this, _, _, cx| {
            this.cover_mode_view
                .update(cx, |view, cx| view.toggle_chrome(cx));
            this.cover_volume.update(cx, |v, cx| v.collapse(cx));
        }))
        .child(svg().path(icon).size(px(20.)).text_color(fg))
}

fn cover_mode_button(
    active: bool,
    colors: TabColors,
    scale: f32,
    cx: &mut Context<MainView>,
) -> impl IntoElement {
    let fg = if active {
        colors.primary
    } else {
        colors.foreground
    };
    let active_bg = colors.active_bg;
    let hover_bg = colors.hover_bg;

    div()
        .id("tab_cover_mode")
        .focusable()
        .tab_stop(true)
        .role(gpui::Role::Button)
        .aria_label("Now playing")
        .focus_visible(|s| s.border_1().border_color(Colors::primary(cx)))
        .size(px(36. * scale))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .when(active, move |d| d.bg(active_bg))
        .hover(move |s| s.bg(hover_bg))
        .tooltip(|window, cx| Tooltip::new(tr().cover_mode.clone()).build(window, cx))
        .on_click(cx.listener(move |this, _, window, cx| {
            this.clear_search(window, cx);
            this.set_cover_mode(!this.cover_mode, cx);
        }))
        .child(
            svg()
                .path("icons/s1-cover.svg")
                .size(px(20. * scale))
                .text_color(fg),
        )
}

/// Current track id, as a number that changes exactly when the track does.
///
/// Used as an animation key, so it has to be stable across re-renders: the same
/// track must produce the same key or the animation would restart every frame.
fn current_track_key(cx: &App) -> u64 {
    cx.global::<crate::services::Services>()
        .playback_queue
        .borrow()
        .current_track()
        .map(|track| track.id as u64)
        .unwrap_or(0)
}
