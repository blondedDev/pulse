use gpui::{App, KeyBinding, actions};

actions!(
    pulse,
    [
        ToggleSidebar,
        ToggleMini,
        UndoQueue,
        SeekForward,
        SeekBackward,
        NextTrack,
        PreviousTrack,
        VolumeUp,
        VolumeDown,
        PlayPause,
        ExitCoverMode,
        ToggleCoverMode,
        ToggleLyricsPanel,
        ToggleQueuePanel,
        ToggleShuffle,
        CycleRepeat,
        PlayNextHovered,
    ]
);

pub const CONTEXT: &str = "MainView";

pub(crate) const BINDING: &str = "MainView && !Input";

pub fn init(cx: &mut App) {
    let (next, prev) = ("ctrl-right", "ctrl-left");

    cx.bind_keys([
        KeyBinding::new("ctrl-b", ToggleSidebar, Some(BINDING)),
        KeyBinding::new("ctrl-m", ToggleMini, Some(BINDING)),
        KeyBinding::new("ctrl-z", UndoQueue, Some(BINDING)),
        KeyBinding::new("right", SeekForward, Some(BINDING)),
        KeyBinding::new("left", SeekBackward, Some(BINDING)),
        KeyBinding::new(next, NextTrack, Some(BINDING)),
        KeyBinding::new(prev, PreviousTrack, Some(BINDING)),
        KeyBinding::new("up", VolumeUp, Some(BINDING)),
        KeyBinding::new("down", VolumeDown, Some(BINDING)),
        KeyBinding::new("space", PlayPause, Some(BINDING)),
        KeyBinding::new("escape", ExitCoverMode, Some(BINDING)),
        // Cover view is a layer, not a destination: the same key takes it away
        // and leaves you on the screen you opened it from.
        KeyBinding::new("f", ToggleCoverMode, Some(BINDING)),
        // The side panels are layers too, and take the key that names them.
        KeyBinding::new("l", ToggleLyricsPanel, Some(BINDING)),
        KeyBinding::new("p", ToggleQueuePanel, Some(BINDING)),
        // The two playback modes, on the keys their names start with.
        KeyBinding::new("s", ToggleShuffle, Some(BINDING)),
        KeyBinding::new("r", CycleRepeat, Some(BINDING)),
        // On the row under the cursor, like the hover buttons do.
        KeyBinding::new("q", PlayNextHovered, Some(BINDING)),
    ]);
}
