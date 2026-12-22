//! Pulse Rewind: what the listening history adds up to.
//!
//! Everything here is a query over `plays` — no separate statistics table to
//! drift out of sync, and no aggregation job to run. A period is just a
//! timestamp lower bound, which is why switching between them is instant.

use std::time::{SystemTime, UNIX_EPOCH};

use gpui::prelude::FluentBuilder;
use gpui::{
    AppContext, Context, Hsla, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};
use gpui_component::{h_flex, v_flex};
use music_library::{ListeningStats, StatEntry};

use crate::library_service::LibraryEvent;
use crate::services::Services;
use crate::theme_colors::Colors;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Span {
    All,
    Year,
    Quarter,
    Month,
    Week,
    Today,
}

impl Span {
    const ALL: [Self; 6] = [
        Self::Today,
        Self::Week,
        Self::Month,
        Self::Quarter,
        Self::Year,
        Self::All,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Today => "Today",
            Self::Week => "7 days",
            Self::Month => "30 days",
            Self::All => "all time",
            Self::Year => "last 12 months",
            Self::Quarter => "last 90 days",
        }
    }

    /// A lower bound on `plays.started_at`.
    ///
    /// Deliberately a rolling window rather than a calendar year: "last 12
    /// months" needs no timezone-aware year arithmetic, and it cannot show an
    /// empty view on 1 January.
    fn since(self) -> Option<u64> {
        let now = unix_now();
        match self {
            Self::Today => chrono::Local::now()
                .date_naive()
                .and_hms_opt(0, 0, 0)?
                .and_local_timezone(chrono::Local)
                .earliest()
                .map(|t| t.timestamp() as u64),
            Self::Week => Some(now.saturating_sub(7 * 86400)),
            Self::Month => Some(now.saturating_sub(30 * 86400)),
            Self::All => None,
            Self::Year => Some(now.saturating_sub(365 * 86_400)),
            Self::Quarter => Some(now.saturating_sub(90 * 86_400)),
        }
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

#[derive(Default)]
struct Activity {
    recent_days: [u32; 28],
    hours: [u32; 24],
    previous: Option<usize>,
    discovered: usize,
}

fn activity(history: &[music_library::RecentPlay], since: Option<u64>, now: u64) -> Activity {
    use chrono::{Local, Timelike};
    let mut result = Activity::default();
    let mut before = std::collections::HashSet::new();
    let mut current = std::collections::HashSet::new();
    let today = chrono::DateTime::from_timestamp(now as i64, 0)
        .unwrap_or_default()
        .with_timezone(&Local)
        .date_naive();
    if since.is_some() {
        result.previous = Some(0);
    }
    for play in history {
        if let Some(start) = since
            && play.started_at < start
        {
            if play.started_at >= start.saturating_sub(now.saturating_sub(start)) {
                *result.previous.get_or_insert(0) += 1;
            }
            before.insert(play.artist.as_str());
            continue;
        }
        if !play.artist.trim().is_empty() {
            current.insert(play.artist.as_str());
        }
        if let Some(time) = chrono::DateTime::from_timestamp(play.started_at as i64, 0) {
            let local = time.with_timezone(&Local);
            let ago = today.signed_duration_since(local.date_naive()).num_days();
            if (0..28).contains(&ago) {
                result.recent_days[27 - ago as usize] += 1;
            }
            result.hours[local.hour() as usize] += 1;
        }
    }
    result.discovered = current.difference(&before).count();
    result
}

#[test]
fn activity_counts_the_previous_interval_and_distinct_new_artists() {
    let now = 1_700_000_000;
    let history = [
        ("old", 301),
        ("known", 200),
        ("known", 100),
        ("new", 50),
        ("new", 1),
        ("old", 0),
    ]
    .map(|(artist, ago)| music_library::RecentPlay {
        artist: artist.into(),
        title: String::new(),
        album: None,
        started_at: now - ago,
    });
    let report = activity(&history, Some(now - 100), now);
    assert_eq!(report.previous, Some(1));
    assert_eq!(report.discovered, 1);
    assert_eq!(report.recent_days.iter().sum::<u32>(), 4);
    assert_eq!(report.hours.iter().sum::<u32>(), 4);
}

fn export_history(cx: &mut gpui::App) {
    let repo = cx.global::<Services>().library.repo();
    cx.spawn(async move |cx|{
        let Some(file)=rfd::AsyncFileDialog::new().set_file_name("pulse-history.json").save_file().await else{return;};
        let result=cx.background_spawn(async move {
            let history=repo.recent_plays(i64::MAX as usize)?;
            let path=file.path();
            let mut temp=tempfile::NamedTempFile::new_in(path.parent().ok_or_else(||anyhow::anyhow!("Missing parent folder"))?)?;
            {
                let mut out=std::io::BufWriter::new(temp.as_file_mut());
                use std::io::Write;
                out.write_all(b"[")?;
                for (i,play) in history.iter().enumerate(){
                    if i!=0{out.write_all(b",")?;}
                    serde_json::to_writer(&mut out,&serde_json::json!({"artist":play.artist,"title":play.title,"album":play.album,"started_at":play.started_at}))?;
                }
                out.write_all(b"]")?;
                out.flush()?;
            }
            temp.as_file().sync_all()?;
            temp.persist_noclobber(path)?;
            Ok::<_,anyhow::Error>(())
        }).await;
        cx.update(|cx|{
            if let Err(err)=result {crate::error_bridge::push_background_error(cx,"History export",err.to_string());}
            else if let Some(handle)=cx.active_window(){
                use gpui_component::WindowExt;
                let _=handle.update(cx,|_,window,cx|window.push_notification(gpui_component::notification::Notification::success("Listening history exported"),cx));
            }
        });
    }).detach();
}

pub struct RewindView {
    activity: Activity,
    load: Option<gpui::Task<()>>,
    failure: Option<String>,
    span: Span,
    stats: ListeningStats,
    _subscription: Subscription,
}

impl RewindView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let bus = cx.global::<Services>().library_event_bus.clone();
        let subscription = cx.subscribe(&bus, |this, _, event: &LibraryEvent, cx| {
            // A rescan changes what the tracks are, so the summary is worth
            // recomputing; a single play does not, and re-querying on every
            // track change would be noise.
            if matches!(event, LibraryEvent::CatalogChanged) {
                this.reload(cx);
            }
        });
        let mut view = Self {
            span: Span::All,
            activity: Activity::default(),
            load: None,
            failure: None,
            stats: ListeningStats::default(),
            _subscription: subscription,
        };
        view.reload(cx);
        view
    }

    pub(crate) fn reload(&mut self, cx: &mut Context<Self>) {
        let repo = cx.global::<Services>().library.repo();
        let since = self.span.since();
        self.failure = None;
        self.load = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let stats = repo.listening_stats(since, 10)?;
                    let history = repo.recent_plays(i64::MAX as usize)?;
                    Ok::<_, anyhow::Error>((stats, activity(&history, since, unix_now())))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.load = None;
                match result {
                    Ok((stats, activity)) => {
                        this.stats = stats;
                        this.activity = activity;
                    }
                    Err(err) => this.failure = Some(err.to_string()),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
}

impl Render for RewindView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = Colors::muted_foreground(cx);
        let border = Colors::border(cx);
        let active = Colors::list_active(cx);

        let chips = h_flex()
            .flex_wrap()
            .gap_1()
            .children(Span::ALL.into_iter().map(|span| {
                let selected = self.span == span;
                div()
                    .id(span.label())
                    .px_2()
                    .py(px(4.))
                    .rounded_md()
                    .border_1()
                    .border_color(border)
                    .text_xs()
                    .cursor_pointer()
                    .when(selected, |chip| chip.bg(active))
                    .child(span.label())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.span == span {
                            return;
                        }
                        this.span = span;
                        this.reload(cx);
                    }))
            }))
            .child(
                gpui_component::button::Button::new("export-history")
                    .label("Export JSON")
                    .on_click(|_, _, cx| export_history(cx)),
            );
        if self.load.is_some() || self.failure.is_some() {
            return v_flex()
                .p_4()
                .child(chips)
                .child(
                    self.failure
                        .clone()
                        .unwrap_or_else(|| "Reading listening history…".into()),
                )
                .into_any_element();
        }

        if self.stats.is_empty() {
            return v_flex()
                .size_full()
                .gap_4()
                .p_4()
                .child(chips)
                .child(
                    v_flex()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .child(div().text_color(muted).child("Nothing played in this period yet."))
                        .child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child("Rewind counts your listening history, which builds up as you play music."),
                        ),
                )
                .into_any_element();
        }

        let metrics = h_flex()
            .w_full()
            .gap_2()
            .child(metric(self.stats.plays.to_string(), "plays", muted, border))
            .child(metric(
                format_time(self.stats.seconds),
                "listened",
                muted,
                border,
            ))
            .child(metric(
                self.stats.artists.to_string(),
                "artists",
                muted,
                border,
            ))
            .child(metric(
                self.stats.albums.to_string(),
                "albums",
                muted,
                border,
            ))
            .child(metric(self.stats.days.to_string(), "days", muted, border));

        let columns = h_flex()
            .w_full()
            .items_start()
            .gap_6()
            .child(ranked("Top artists", &self.stats.top_artists, muted))
            .child(ranked("Top albums", &self.stats.top_albums, muted))
            .child(ranked("Top tracks", &self.stats.top_tracks, muted));

        v_flex()
            .id("rewind")
            .size_full()
            .gap_5()
            .p_4()
            .overflow_y_scroll()
            .child(chips)
            .child(metrics)
            .child({
                let peak = self
                    .activity
                    .hours
                    .iter()
                    .enumerate()
                    .max_by_key(|(_, count)| *count)
                    .map(|(i, _)| i)
                    .unwrap_or(0);
                let previous = self
                    .activity
                    .previous
                    .map(|p| format!(" · {p} plays in the preceding interval"))
                    .unwrap_or_default();
                div().text_sm().text_color(muted).child(format!(
                    "Busiest hour: {peak:02}:00 · {} first-time artists{previous}",
                    self.activity.discovered
                ))
            })
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child("Daily plays · up to 28 days, oldest first"),
                    )
                    .child(
                        h_flex().gap_1().children(
                            self.activity
                                .recent_days
                                .iter()
                                .enumerate()
                                .map(|(i, count)| {
                                    let max = self
                                        .activity
                                        .recent_days
                                        .iter()
                                        .max()
                                        .copied()
                                        .unwrap_or(1)
                                        .max(1);
                                    let color = if *count == 0 {
                                        Colors::muted(cx)
                                    } else {
                                        Colors::primary(cx)
                                            .opacity(0.25 + 0.75 * (*count as f32 / max as f32))
                                    };
                                    let label = format!("{} days ago · {count} plays", 27 - i);
                                    div()
                                        .id(("activity", i))
                                        .flex_1()
                                        .h(px(18.))
                                        .rounded_sm()
                                        .bg(color)
                                        .tooltip(move |window, cx| {
                                            gpui_component::tooltip::Tooltip::new(label.clone())
                                                .build(window, cx)
                                        })
                                }),
                        ),
                    ),
            )
            .child(columns)
            .into_any_element()
    }
}

fn format_time(seconds: u64) -> String {
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    if hours > 0 {
        format!("{hours}h {minutes}m")
    } else if minutes > 0 {
        format!("{minutes}m")
    } else {
        format!("{seconds}s")
    }
}

fn metric(value: String, label: &'static str, muted: Hsla, border: Hsla) -> impl IntoElement {
    v_flex()
        .flex_1()
        .gap_1()
        .p_3()
        .rounded_lg()
        .border_1()
        .border_color(border)
        .child(div().text_xl().child(value))
        .child(div().text_xs().text_color(muted).child(label))
}

fn ranked(title: &'static str, entries: &[StatEntry], muted: Hsla) -> impl IntoElement {
    v_flex()
        .flex_1()
        .gap_2()
        .overflow_hidden()
        .child(div().text_xs().text_color(muted).child(title))
        .children(entries.iter().enumerate().map(|(ix, entry)| {
            h_flex()
                .w_full()
                .gap_2()
                .items_center()
                .child(
                    div()
                        .w(px(16.))
                        .flex_shrink_0()
                        .text_xs()
                        .text_color(muted)
                        .child(format!("{}", ix + 1)),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .overflow_hidden()
                        .child(div().text_sm().text_ellipsis().child(entry.name.clone()))
                        .children(entry.subtitle.clone().map(|subtitle| {
                            div()
                                .text_xs()
                                .text_color(muted)
                                .text_ellipsis()
                                .child(subtitle)
                        })),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_xs()
                        .text_color(muted)
                        .child(format!("{}", entry.plays)),
                )
        }))
}
