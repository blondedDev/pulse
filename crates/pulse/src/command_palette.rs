//! Ctrl+K command palette.
//!
//! One fuzzy search over everything the library can reach — tracks, albums,
//! artists, playlists — plus a few app actions.
//!
//! SQLite snapshots and matching run on the background executor. Dropping a
//! task prevents stale results replacing the latest input.
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, FocusHandle, InteractiveElement,
    IntoElement, KeyBinding, MouseButton, ParentElement, SharedString, StatefulInteractiveElement,
    Styled, Subscription, Window, actions, div, px, svg,
};
use gpui_component::{
    h_flex,
    input::{Input, InputEvent, InputState},
    v_flex,
};

use crate::library_service::LibraryEvent;

use crate::services::Services;
use crate::theme_colors::Colors;

/// Rows drawn at once. Also the cap on how far the window can show.
const VISIBLE_ROWS: usize = 8;
const ROW_HEIGHT: f32 = 36.;
const PANEL_WIDTH: f32 = 620.;

actions!(
    command_palette,
    [
        CloseCommandPalette,
        PaletteNext,
        PalettePrev,
        ToggleCommandPalette
    ]
);

pub const KEY_CONTEXT: &str = "CommandPalette";

/// Register the palette's own keys. Scoped to its key context, so they only fire
/// while it is on screen and focused. `Input` propagates keys it does not use,
/// which is why the arrows can be claimed here.
pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", CloseCommandPalette, Some(KEY_CONTEXT)),
        KeyBinding::new("down", PaletteNext, Some(KEY_CONTEXT)),
        KeyBinding::new("up", PalettePrev, Some(KEY_CONTEXT)),
        // While the palette is up its own input has focus, which is exactly the
        // case the main-window binding below excludes itself from — so the
        // toggle is bound here too, or Ctrl+K would open it and then not close it.
        KeyBinding::new("ctrl-k", ToggleCommandPalette, Some(KEY_CONTEXT)),
        KeyBinding::new(
            "ctrl-k",
            ToggleCommandPalette,
            Some(crate::keyboard_shortcuts::BINDING),
        ),
    ]);
}

/// An app action the palette can run. Kept as a closed enum rather than a
/// closure so it stays `Copy` and the palette does not have to know how any of
/// it works — `MainView` does that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteAction {
    ToggleQueue,
    ToggleLyrics,
    ToggleCoverMode,
    OpenSettings,
    AcquireMusic,
    Mini,
    Sidebar,
    LibrarySettings,
    PlaybackSettings,
    AdvancedSettings,
    RevealFile,
}

impl PaletteAction {
    const ALL: [Self; 11] = [
        Self::ToggleQueue,
        Self::ToggleLyrics,
        Self::ToggleCoverMode,
        Self::OpenSettings,
        Self::AcquireMusic,
        Self::Mini,
        Self::Sidebar,
        Self::LibrarySettings,
        Self::PlaybackSettings,
        Self::AdvancedSettings,
        Self::RevealFile,
    ];

    fn label(self) -> SharedString {
        match self {
            Self::ToggleQueue => "Toggle queue",
            Self::ToggleLyrics => "Toggle lyrics",
            Self::ToggleCoverMode => "Toggle cover mode",
            Self::OpenSettings => "Open settings",
            Self::AcquireMusic => "Get music…",
            Self::Mini => "Mini player · Ctrl+M",
            Self::Sidebar => "Toggle library · Ctrl+B",
            Self::LibrarySettings => "Settings: library and music folders",
            Self::PlaybackSettings => "Settings: playback, queue and sleep timer",
            Self::AdvancedSettings => "Settings: backups, storage and diagnostics",
            Self::RevealFile => "Reveal current song in file manager",
        }
        .into()
    }
}

/// What the palette asks the app to do. `MainView` handles these, so the palette
/// never reaches into the library view or the queue itself.
#[derive(Clone, Debug)]
pub enum CommandPaletteEvent {
    /// The palette closed, however it closed (Escape, a chosen result, a
    /// backdrop click). The window owner uses this to take focus back: while the
    /// palette is up its input owns focus, and leaving it there kills every
    /// global shortcut until the window is clicked again.
    Closed,
    QueueTrack(i64),
    PlayTrack {
        track_id: i64,
        album_id: Option<i64>,
    },
    OpenAlbum(i64),
    OpenArtist {
        artist_id: i64,
        from_track: Option<i64>,
    },
    OpenPlaylist(i64),
    RunAction(PaletteAction),
}

/// Result groups, in the order they sort and the order they are offered as
/// scopes. Derived `Ord` is the declaration order, which is load-bearing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Group {
    Action,
    Track,
    Album,
    Artist,
    Playlist,
}

impl Group {
    fn label(self) -> &'static str {
        match self {
            Self::Action => "Action",
            Self::Track => "Track",
            Self::Album => "Album",
            Self::Artist => "Artist",
            Self::Playlist => "Playlist",
        }
    }
}

#[derive(Clone, Debug)]
enum Target {
    Track { id: i64, album_id: Option<i64> },
    Album(i64),
    Artist { id: i64 },
    Playlist(i64),
    Action(PaletteAction),
}

struct Candidate {
    facts: Option<Facts>,
    group: Group,
    label: SharedString,
    detail: SharedString,
    /// What fuzzy matching runs against — label plus whatever else is worth
    /// typing ("artist album" finds a track).
    haystack: String,
    target: Target,
}

/// Read the scope prefix off a query. `>` actions, `@` artists, `a:` albums,
/// `p:` playlists; anything else searches everything.
fn scope_of(query: &str) -> (Option<Group>, &str) {
    for (prefix, group) in [
        (">", Group::Action),
        ("@", Group::Artist),
        ("#", Group::Track),
        ("a:", Group::Album),
        ("p:", Group::Playlist),
    ] {
        if let Some(rest) = query.strip_prefix(prefix) {
            return (Some(group), rest);
        }
    }
    (None, query)
}

pub struct CommandPalette {
    open: bool,
    query: String,
    input: Entity<InputState>,
    focus_handle: FocusHandle,
    candidates: std::sync::Arc<Vec<Candidate>>,
    search: Option<gpui::Task<()>>,
    load: Option<gpui::Task<()>>,
    pending: Option<(bool, bool)>,
    failure: Option<String>,
    loaded_at: Option<std::time::Instant>,
    /// Indices into `candidates`, already ordered for display.
    results: Vec<usize>,
    selected: usize,
    /// First row drawn, so the selection stays on screen.
    window_start: usize,
    limit: usize,
    _input_subscription: Subscription,
    _library_subscription: Subscription,
}

impl EventEmitter<CommandPaletteEvent> for CommandPalette {}

impl CommandPalette {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(SEARCH_PLACEHOLDER));

        let input_subscription =
            cx.subscribe(&input, |this, _, event: &InputEvent, cx| match event {
                InputEvent::Change => {
                    this.query = this.input.read(cx).value().to_string();
                    this.pending = None;
                    this.recompute(cx);
                    cx.notify();
                }
                InputEvent::PressEnter { shift, secondary } => this.confirm(*shift, *secondary, cx),
                _ => {}
            });

        // The library moving under an open palette would leave stale targets.
        let library_event_bus = cx.global::<Services>().library_event_bus.clone();
        let library_subscription =
            cx.subscribe(&library_event_bus, |this, _, event: &LibraryEvent, cx| {
                if matches!(
                    event,
                    LibraryEvent::CatalogChanged
                        | LibraryEvent::PlaylistsChanged
                        | LibraryEvent::TagsSaved
                ) {
                    this.loaded_at = None;
                    if !this.open {
                        this.candidates = Default::default();
                        return;
                    }
                    this.reload(cx);
                    cx.notify();
                }
            });

        Self {
            open: false,
            query: String::new(),
            input,
            focus_handle: cx.focus_handle(),
            load: None,
            search: None,
            failure: None,
            pending: None,
            loaded_at: None,
            candidates: Default::default(),
            results: Vec::new(),
            selected: 0,
            window_start: 0,
            limit: VISIBLE_ROWS,
            _input_subscription: input_subscription,
            _library_subscription: library_subscription,
        }
    }

    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = true;
        self.query.clear();
        self.input
            .update(cx, |input, cx| input.set_value("", window, cx));
        if self.loaded_at.is_some_and(|at| at.elapsed().as_secs() < 30) {
            self.recompute(cx)
        } else {
            self.reload(cx)
        }
        self.input.update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    pub fn open_query(&mut self, query: String, window: &mut Window, cx: &mut Context<Self>) {
        self.open(window, cx);
        self.input
            .update(cx, |s, cx| s.set_value(query, window, cx));
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        self.open = false;
        self.search = None;
        self.load = None;
        self.pending = None;
        self.query.clear();
        self.results.clear();
        cx.emit(CommandPaletteEvent::Closed);
        cx.notify();
    }

    pub fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open {
            self.close(cx);
        } else {
            self.open(window, cx);
        }
    }

    pub fn select_next(&mut self, cx: &mut Context<Self>) {
        if self.results.is_empty() {
            return;
        }
        self.selected = (self.selected + 1) % self.results.len();
        self.follow_selection();
        cx.notify();
    }

    pub fn select_prev(&mut self, cx: &mut Context<Self>) {
        if self.results.is_empty() {
            return;
        }
        self.selected = if self.selected == 0 {
            self.results.len() - 1
        } else {
            self.selected - 1
        };
        self.follow_selection();
        cx.notify();
    }

    /// Keep the drawn window on the selection. Cheap because the window is a
    /// slice, not a scroll offset to negotiate with a scroller.
    fn follow_selection(&mut self) {
        let last_start = self.results.len().saturating_sub(self.limit);
        if self.selected < self.window_start {
            self.window_start = self.selected;
        } else if self.selected >= self.window_start + self.limit {
            self.window_start = self.selected + 1 - self.limit;
        }
        self.window_start = self.window_start.min(last_start);
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        let lib = &cx.global::<Services>().library;
        let repo = lib.repo();
        let grouping = lib.artists_grouping();
        self.loaded_at = None;
        self.candidates = Default::default();
        self.results.clear();
        self.search = None;
        self.failure = None;
        self.load = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { build_candidates(repo.as_ref(), grouping) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.load = None;
                match result {
                    Ok(items) => {
                        this.loaded_at = Some(std::time::Instant::now());
                        this.candidates = items.into();
                        this.recompute(cx);
                    }
                    Err(e) => this.failure = Some(format!("Could not read library: {e}")),
                }
                cx.notify();
            });
        }));
    }

    fn recompute(&mut self, cx: &mut Context<Self>) {
        self.selected = 0;
        self.window_start = 0;
        self.results.clear();
        self.search = None;
        if self.load.is_some() {
            return;
        }
        let candidates = self.candidates.clone();
        let query = self.query.clone();
        if query.trim().is_empty() {
            self.results = (0..PaletteAction::ALL.len().min(candidates.len())).collect();
            return;
        }
        self.search = Some(cx.spawn(async move |this, cx| {
            if candidates.len() > 10000 {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(24))
                    .await;
            }
            let results = cx
                .background_spawn(async move { rank(&query, &candidates) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.search = None;
                this.results = results;
                if let Some((shift, secondary)) = this.pending.take() {
                    this.confirm(shift, secondary, cx);
                }
                cx.notify();
            });
        }));
    }

    fn confirm(&mut self, shift: bool, secondary: bool, cx: &mut Context<Self>) {
        if self.search.is_some() || self.load.is_some() {
            if !self.query.trim().is_empty() {
                self.pending = Some((shift, secondary));
            }
            return;
        }
        let Some(&ix) = self.results.get(self.selected) else {
            return;
        };
        let event = match &self.candidates[ix].target {
            Target::Track { id, .. } if shift => CommandPaletteEvent::QueueTrack(*id),
            Target::Track {
                album_id: Some(id), ..
            } if secondary => CommandPaletteEvent::OpenAlbum(*id),
            Target::Track { id, album_id } => CommandPaletteEvent::PlayTrack {
                track_id: *id,
                album_id: *album_id,
            },
            Target::Album(id) => CommandPaletteEvent::OpenAlbum(*id),
            Target::Artist { id } => CommandPaletteEvent::OpenArtist {
                artist_id: *id,
                from_track: None,
            },
            Target::Playlist(id) => CommandPaletteEvent::OpenPlaylist(*id),
            Target::Action(action) => CommandPaletteEvent::RunAction(*action),
        };
        if !self.query.trim().is_empty() {
            let recent = &mut cx
                .global_mut::<crate::settings_store::SettingsStore>()
                .settings
                .session
                .recent;
            recent.retain(|q| q != &self.query);
            recent.insert(0, self.query.clone());
            recent.truncate(5);
        }
        cx.emit(event);
        self.close(cx);
    }
}

#[derive(Clone, Copy)]
struct Facts {
    plays: u32,
    last: Option<u64>,
    added: i64,
    art: bool,
}

/// Fold the catalog once. Keep dots for the extension rule, turn other
/// punctuation into separators so "AC/DC" also matches "ac dc".
fn fold(text: &str) -> String {
    text.chars()
        .map(|c| {
            let c = nucleo_matcher::chars::normalize(nucleo_matcher::chars::to_lower_case(c));
            if c.is_alphanumeric() || c == '.' {
                c
            } else {
                ' '
            }
        })
        .collect()
}

/// A contiguous word beats a scattered one. For non-contiguous matches,
/// limit the gap to avoid matching a few initials across an entire path.
fn term_score(text: &str, term: &str) -> Option<usize> {
    if let Some(pos) = text.find(term) {
        return Some(if pos == 0 {
            0
        } else if text.as_bytes()[pos - 1] == b' ' {
            1
        } else {
            2
        });
    }
    if term.len() < 3 || !term.is_ascii() {
        return None;
    }
    let mut cursor = 0;
    let mut start = 0;
    for (i, b) in term.bytes().enumerate() {
        let pos = cursor + text.as_bytes()[cursor..].iter().position(|c| *c == b)?;
        if i == 0 {
            start = pos;
        }
        cursor = pos + 1;
    }
    let gaps = cursor - start - term.len();
    (gaps <= term.len() * 2).then_some(3 + gaps)
}

fn rank(query: &str, items: &[Candidate]) -> Vec<usize> {
    let (scope, needle) = scope_of(query.trim());
    let mut words = needle.split_whitespace().peekable();
    let now = chrono::Utc::now().timestamp();
    let mut rules = Vec::new();
    while let Some(&word) = words.peek() {
        if !matches!(
            word,
            "is:new"
                | "is:unplayed"
                | "is:forgotten"
                | "is:recent"
                | "is:popular"
                | "is:no-art"
                | "is:no-tags"
        ) && !word.starts_with("format:")
            && !word.starts_with("plays:")
        {
            break;
        }
        rules.push(word);
        words.next();
    }
    let needle = fold(&words.collect::<Vec<_>>().join(" "));
    let needle = needle.trim();
    let eligible = items.iter().enumerate().filter(|(_, c)| {
        scope.is_none_or(|g| c.group == g)
            && rules.iter().all(|rule| {
                let Some(f) = c.facts else {
                    return false;
                };
                match *rule {
                    "is:unplayed" => f.plays == 0,
                    "is:recent" => f.last.is_some(),
                    "is:popular" => f.plays > 0,
                    "is:forgotten" => {
                        f.plays >= 3 && f.last.is_some_and(|t| (t as i64) < now - 180 * 86400)
                    }
                    "is:new" => f.added >= now - 14 * 86400,
                    "is:no-art" => !f.art,
                    "is:no-tags" => c.detail.is_empty() || c.label.is_empty(),
                    _ if rule.starts_with("format:") => c
                        .haystack
                        .rsplit_once('.')
                        .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case(&rule[7..])),
                    _ => rule[6..].parse::<u32>().is_ok_and(|min| f.plays >= min),
                }
            })
    });
    if needle.is_empty() {
        let mut ids: Vec<_> = eligible.map(|(i, _)| i).collect();
        if let Some(rule) = rules.first() {
            ids.sort_by_key(|i| {
                let f = items[*i].facts.unwrap();
                std::cmp::Reverse(match *rule {
                    "is:popular" => u64::from(f.plays),
                    "is:new" => f.added as u64,
                    _ => f.last.unwrap_or(0),
                })
            });
        }
        return ids;
    }
    let terms = needle.split_whitespace().collect::<Vec<_>>();
    let mut matches = Vec::new();
    for (i, item) in eligible {
        let Some(score) = terms.iter().try_fold(0usize, |sum, term| {
            term_score(&item.haystack, term).map(|v| sum + v)
        }) else {
            continue;
        };
        let exact = item.label.eq_ignore_ascii_case(needle);
        matches.push((!exact, score, item.group, i));
    }
    matches.sort_unstable();
    matches.into_iter().map(|k| k.3).collect()
}

const SEARCH_PLACEHOLDER: &str =
    "Search tracks, albums, artists…  ( > actions · @ artists · a: albums · p: playlists )";

/// Snapshot everything searchable. One pass over the library listings, which is
/// a single query rather than one per track.
fn build_candidates(
    library: &dyn music_library::LibraryRepository,
    grouping: music_library::ArtistGrouping,
) -> anyhow::Result<Vec<Candidate>> {
    let mut out = Vec::new();

    for action in PaletteAction::ALL {
        let label = action.label();
        out.push(Candidate {
            facts: None,
            group: Group::Action,
            label: label.clone(),
            detail: SharedString::default(),
            haystack: label.to_string(),
            target: Target::Action(action),
        });
    }

    for listing in library.track_listings()? {
        let mut haystack = listing.title.clone();
        if !listing.artist.is_empty() {
            haystack.push(' ');
            haystack.push_str(&listing.artist);
        }
        if let Some(album) = &listing.album {
            haystack.push(' ');
            haystack.push_str(album);
        }
        haystack.push(' ');
        haystack.push_str(&listing.path);
        out.push(Candidate {
            facts: Some(Facts {
                plays: listing.plays,
                last: listing.last_played,
                added: listing.added_at,
                art: listing.has_cover,
            }),
            group: Group::Track,
            label: listing.title.clone().into(),
            detail: listing.artist.clone().into(),
            haystack,
            target: Target::Track {
                id: listing.track_id,
                album_id: listing.album_id,
            },
        });
    }

    for album in library.albums()? {
        let detail = if album.artist_name.is_empty() {
            album.year.map(|y| y.to_string()).unwrap_or_default()
        } else {
            album.artist_name.clone()
        };
        out.push(Candidate {
            facts: None,
            group: Group::Album,
            label: album.title.clone().into(),
            detail: detail.into(),
            haystack: format!("{} {}", album.title, album.artist_name),
            target: Target::Album(album.id),
        });
    }

    for artist in library.artists(grouping)? {
        out.push(Candidate {
            facts: None,
            group: Group::Artist,
            label: artist.name.clone().into(),
            detail: SharedString::default(),
            haystack: artist.name.clone(),
            target: Target::Artist { id: artist.id },
        });
    }

    for playlist in library.playlists()? {
        out.push(Candidate {
            facts: None,
            group: Group::Playlist,
            label: playlist.name.clone().into(),
            detail: SharedString::default(),
            haystack: playlist.name.clone(),
            target: Target::Playlist(playlist.id),
        });
    }

    for candidate in &mut out {
        candidate.haystack = fold(&candidate.haystack);
    }
    Ok(out)
}

impl gpui::Render for CommandPalette {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return div().into_any_element();
        }

        let popover_bg = crate::cover_backdrop::popover_bg(
            Colors::popover(cx),
            crate::cover_backdrop::veil_factor(cx),
        );
        let border = Colors::border(cx);
        let muted_fg = Colors::muted_foreground(cx);
        let foreground = Colors::foreground(cx);
        let accent_fg = Colors::accent_foreground(cx);
        let hover_bg = Colors::list_hover(cx);
        let selected_bg = Colors::list_active(cx);
        let selected_border = Colors::list_active_border(cx);

        let viewport = window.viewport_size();
        self.limit = (((f32::from(viewport.height) * 0.85 - 205.) / ROW_HEIGHT) as usize)
            .clamp(1, VISIBLE_ROWS);
        self.follow_selection();
        let entity = cx.entity();

        let backdrop = {
            let palette = entity.clone();
            div()
                .absolute()
                .left(px(0.))
                .top(px(0.))
                .w(viewport.width)
                .h(viewport.height)
                .occlude()
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    palette.update(cx, |state, cx| state.close(cx));
                })
        };

        let window_start = self.window_start.min(self.results.len());
        let window_end = (window_start + self.limit).min(self.results.len());

        let rows: Vec<AnyElement> = (window_start..window_end)
            .map(|ix| {
                let candidate_ix = self.results[ix];
                let candidate = &self.candidates[candidate_ix];
                let selected = ix == self.selected;
                let group = candidate.group;
                let label = candidate.label.clone();
                let detail = candidate.detail.clone();
                let palette = entity.clone();

                h_flex()
                    .id(("palette-row", ix))
                    .w_full()
                    .h(px(ROW_HEIGHT))
                    .px_3()
                    .gap_3()
                    .items_center()
                    .rounded(px(6.))
                    .when(selected, |row| {
                        row.bg(selected_bg).border_1().border_color(selected_border)
                    })
                    .when(!selected, |row| row.hover(move |s| s.bg(hover_bg)))
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        palette.update(cx, |state, cx| {
                            state.selected = ix;
                            state.confirm(false, false, cx);
                        });
                    })
                    .child(
                        div().flex_1().overflow_hidden().child(
                            div()
                                .text_sm()
                                .text_color(foreground)
                                .overflow_hidden()
                                .text_ellipsis()
                                .child(label),
                        ),
                    )
                    .when(!detail.is_empty(), |row| {
                        row.child(
                            div()
                                .max_w(px(220.))
                                .text_xs()
                                .text_color(muted_fg)
                                .overflow_hidden()
                                .text_ellipsis()
                                .child(detail),
                        )
                    })
                    .child(
                        div()
                            .text_xs()
                            .text_color(if selected { accent_fg } else { muted_fg })
                            .child(group.label()),
                    )
                    .into_any_element()
            })
            .collect();

        let body: AnyElement = if let Some(error) = &self.failure {
            div().p_3().child(error.clone()).into_any_element()
        } else if self.load.is_some() || self.search.is_some() {
            div().p_3().child("Searching…").into_any_element()
        } else if self.query.trim().is_empty() {
            v_flex()
                .w_full()
                .children(rows)
                .child(
                    div()
                        .px_3()
                        .pt_2()
                        .text_xs()
                        .text_color(muted_fg)
                        .child("Filters: is:new · is:recent · is:popular · is:unplayed · is:forgotten · is:no-art · format:flac"),
                )
                .into_any_element()
        } else if self.results.is_empty() {
            v_flex()
                .px_3()
                .py_4()
                .text_sm()
                .text_color(muted_fg)
                .child("No matches")
                .into_any_element()
        } else {
            v_flex().w_full().children(rows).into_any_element()
        };

        let list = v_flex()
            .id("palette-list")
            .key_context(KEY_CONTEXT)
            .on_scroll_wheel(cx.listener(|this,event:&gpui::ScrollWheelEvent,_,cx|{
                if event.delta.pixel_delta(px(20.)).y>px(0.){this.select_prev(cx);}else{this.select_next(cx);}
                cx.stop_propagation();
            }))
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &CloseCommandPalette, _, cx| this.close(cx)))
            .on_action(cx.listener(|this, _: &PaletteNext, _, cx| this.select_next(cx)))
            .on_action(cx.listener(|this, _: &PalettePrev, _, cx| this.select_prev(cx)))
            .w(px(PANEL_WIDTH).min(viewport.width-px(24.)))
            // Keep the backdrop out of the hit-test list for clicks that land
            // on the panel itself: without it the backdrop's mouse-down ran
            // after the row's and closed the palette before the click landed.
            .occlude()
            .overflow_hidden()
            .rounded(px(12.))
            .border_1()
            .border_color(border)
            .bg(popover_bg)
            .shadow_lg()
            .child(
                h_flex()
                    .w_full()
                    .px_3()
                    .py_2()
                    .gap_2()
                    .items_center()
                    .border_b_1()
                    .border_color(border)
                    .child(
                        svg()
                            .path("icons/s1-search.svg")
                            .size(px(16.))
                            .text_color(muted_fg),
                    )
                    .child(
                        div()
                            .flex_1()
                            .child(Input::new(&self.input).focus_bordered(false)),
                    ),
            )
            .child(body)
            .when(!self.query.is_empty(),|d|{
                let saved=cx.global::<crate::settings_store::SettingsStore>().settings.session.smart.contains(&self.query);
                let mut commands=h_flex().gap_2().px_2().child(gpui_component::button::Button::new("save-smart").label(if saved{"Remove saved search"}else{"Save smart playlist"}).on_click(cx.listener(|this,_,_,cx|{
                    let store=cx.global_mut::<crate::settings_store::SettingsStore>();
                    let smart=&mut store.settings.session.smart;
                    if smart.contains(&this.query){smart.retain(|q|q!=&this.query);}else{smart.push(this.query.clone());}
                    let _=store.save();
                    cx.notify();
                })));
                if self.results.iter().any(|i|self.candidates[*i].group==Group::Track) {
                    commands=commands.child(gpui_component::button::Button::new("queue-results").label("Queue matching tracks").on_click(cx.listener(|this,_,_,cx|{
                        let ids=this.results.iter().filter_map(|i|match this.candidates[*i].target{Target::Track{id,..}=>Some(id),_=>None}).collect::<Vec<_>>();
                        let repo=cx.global::<Services>().library.repo();
                        cx.spawn(async move|_,cx|{
                            let result=cx.background_spawn(async move {
                                let mut tracks=repo.tracks_by_ids(&ids)?.into_iter().map(|t|(t.id,t)).collect::<std::collections::HashMap<_,_>>();
                                Ok::<_,anyhow::Error>(ids.into_iter().filter_map(|id|tracks.remove(&id)).collect::<Vec<_>>())
                            }).await;
                            cx.update(|cx|match result {
                                Ok(tracks)=>crate::track_list::append_tracks_to_queue(tracks.into_iter().map(std::rc::Rc::new).collect(),cx),
                                Err(e)=>{crate::error_bridge::push_background_error(cx,"Queue tracks",e.to_string());}
                            });
                        }).detach();
                        this.close(cx);
                    })));
                }
                d.child(commands)
            })
            .when(self.query.is_empty(),|d|{
                let recent=cx.global::<crate::settings_store::SettingsStore>().settings.session.recent.clone();
                if recent.is_empty(){return d;}
                let mut row=h_flex().gap_1().px_2();
                for (i,q) in recent.into_iter().take(3).enumerate(){
                    row=row.child(gpui_component::button::Button::new(("recent-search",i)).label(q.chars().take(16).collect::<String>()).on_click(cx.listener(move|this,_,window,cx|this.input.update(cx,|s,cx|s.set_value(q.clone(),window,cx)))));
                }
                d.child(row.child(gpui_component::button::Button::new("clear-recent").label("Clear").on_click(cx.listener(|_,_,_,cx|{
                    let store=cx.global_mut::<crate::settings_store::SettingsStore>();
                    store.settings.session.recent.clear();
                    let _=store.save();
                    cx.notify();
                }))))
            })
            .child(div().px_3().py_2().text_xs().text_color(muted_fg).child("Enter  Open or play     Shift Enter  Play next     Ctrl Enter  Show album     Esc  Close"));

        let top_offset = (viewport.height * 0.12).max(px(48.));

        div()
            .absolute()
            .left(px(0.))
            .top(px(0.))
            .w(viewport.width)
            .h(viewport.height)
            .child(backdrop)
            .child(
                v_flex()
                    .absolute()
                    .top(top_offset)
                    .left(px(0.))
                    .w(viewport.width)
                    .items_center()
                    .child(list),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn search_fixture() -> Vec<Candidate> {
        vec![
            Candidate {
                group: Group::Action,
                label: "Toggle queue".into(),
                detail: "".into(),
                haystack: fold("Toggle queue"),
                facts: None,
                target: Target::Action(PaletteAction::ToggleQueue),
            },
            Candidate {
                group: Group::Track,
                label: "Queue".into(),
                detail: "Artist".into(),
                haystack: fold("Queue Artist /music/hidden.flac"),
                facts: Some(Facts {
                    plays: 0,
                    last: None,
                    added: 0,
                    art: false,
                }),
                target: Target::Track {
                    id: 1,
                    album_id: None,
                },
            },
        ]
    }

    #[test]
    fn exact_title_beats_action_and_path_filters_compose() {
        let items = search_fixture();
        assert_eq!(rank("queue", &items)[0], 1);
        assert_eq!(rank("qUeue", &items)[0], 1);
        assert_eq!(fold("Björk / AC-DC"), "bjork   ac dc");
        assert!(term_score("radiohead", "rdhd").is_some());
        assert_eq!(rank("is:unplayed format:flac hidden", &items), [1]);
        assert!(rank("is:popular", &items).is_empty());
        assert_eq!(rank("is:no-art", &items), [1]);
        assert_eq!(rank(">queue", &items), [0]);
    }

    #[test]
    #[ignore = "manual search latency measurement"]
    fn search_benchmark() {
        let mut items = Vec::new();
        for count in [1000, 10000, 50000, 100000] {
            while items.len() < count {
                let i = items.len();
                let title = format!("Track {i} artist {} music /album/{i}.flac", i % 100);
                items.push(Candidate {
                    group: Group::Track,
                    label: format!("Track {i}").into(),
                    detail: "".into(),
                    haystack: fold(&title),
                    facts: None,
                    target: Target::Track {
                        id: i as i64,
                        album_id: None,
                    },
                });
            }
            let mut samples = Vec::new();
            for _ in 0..5 {
                for query in ["track 567", "music", "artist 42", "missingfile"] {
                    let t = std::time::Instant::now();
                    std::hint::black_box(rank(query, &items));
                    samples.push(t.elapsed());
                }
            }
            samples.sort();
            println!(
                "{count} candidates: median {:?} p95 {:?}",
                samples[9], samples[18]
            );
        }
    }

    #[test]
    fn a_bare_query_has_no_scope() {
        assert_eq!(scope_of("pneuma"), (None, "pneuma"));
        assert_eq!(scope_of(""), (None, ""));
    }

    #[test]
    fn prefixes_narrow_to_one_group() {
        assert_eq!(scope_of(">queue"), (Some(Group::Action), "queue"));
        assert_eq!(scope_of("@tool"), (Some(Group::Artist), "tool"));
        assert_eq!(scope_of("a:fear"), (Some(Group::Album), "fear"));
        assert_eq!(scope_of("p:mix"), (Some(Group::Playlist), "mix"));
    }

    #[test]
    fn a_bare_prefix_is_a_scope_with_an_empty_needle() {
        assert_eq!(scope_of(">"), (Some(Group::Action), ""));
        assert_eq!(scope_of("@"), (Some(Group::Artist), ""));
    }

    /// The whole point of `a:` rather than `a`: a title that merely starts with a
    /// scope letter must still search everything.
    #[test]
    fn a_word_that_only_starts_like_a_prefix_is_not_one() {
        assert_eq!(scope_of("pink floyd"), (None, "pink floyd"));
        assert_eq!(scope_of("atom heart mother"), (None, "atom heart mother"));
        assert_eq!(scope_of("paranoid android"), (None, "paranoid android"));
    }

    #[test]
    fn groups_sort_in_the_order_they_are_offered() {
        assert!(Group::Action < Group::Track);
        assert!(Group::Track < Group::Album);
        assert!(Group::Album < Group::Artist);
        assert!(Group::Artist < Group::Playlist);
    }
}
