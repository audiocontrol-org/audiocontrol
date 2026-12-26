//! Bar lengths of the song being worked on, measured as it is used.
//!
//! The MC-500 reports its position as a count of sixteenth notes (Song
//! Position Pointer) and never sends time signatures, while LUNA's control
//! surface works in bars. Converting needs the length of every bar before
//! the position. [`SongBars`] measures those from two things that happen in
//! normal use:
//!
//! - **LUNA playing.** Its display runs through every beat of a bar.
//! - **The MC-500 being stepped bar by bar.** The gap between one bar's
//!   start and the next is the first one's length: 16 for 4/4, 28 for 7/4.
//!
//! Bars not measured yet count as 4/4. Nothing is written to disk, and a
//! bar that measures differently from before discards the rest, since it
//! means the song was edited or another one was opened.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tracing::{debug, info};

use crate::mcu::{DigitUpdate, PositionTracker};

/// Length of a 4/4 bar in sixteenth notes.
const COMMON_TIME: u32 = 16;

/// Step sizes from the MC-500 that can reveal an unexpected bar length.
/// Smaller ones are moves within a bar; larger ones may be several bars.
const PLAUSIBLE_STEP: std::ops::Range<u32> = 5..2 * COMMON_TIME;

/// LUNA's display counts 960 ticks to the quarter note.
const TICKS_PER_SIXTEENTH: u32 = 240;

/// Shared between the MIDI input callback and the MIDI loop.
pub type SharedSongBars = Arc<Mutex<SongBars>>;

#[derive(Debug, Default)]
pub struct SongBars {
    /// Measured lengths in sixteenths, by bar number.
    measured: BTreeMap<u32, u32>,
    /// Where the MC-500 last said it was, unless it has played since:
    /// it can stop partway through a bar.
    last_position: Option<u32>,
    playback: PlaybackWatcher,
}

impl SongBars {
    /// The bar containing a position in sixteenths.
    pub fn bar_at(&self, position: u32) -> u32 {
        let (mut bar, mut start) = (1, 0);
        loop {
            let next = start + self.length(bar);
            if next > position {
                return bar;
            }
            (bar, start) = (bar + 1, next);
        }
    }

    /// The position in sixteenths where a bar starts. Bar 0, LUNA's partial
    /// bar ahead of the downbeat, maps to the start of bar 1.
    pub fn start_of(&self, bar: u32) -> u32 {
        (1..bar).fold(0, |start, b| start.saturating_add(self.length(b)))
    }

    /// Handle a position from the MC-500 and return the bar it is in.
    pub fn on_position(&mut self, position: u32) -> u32 {
        let from = self.last_position.replace(position);
        if let Some(from) = from.filter(|from| *from < position) {
            let bar = self.bar_at(from);
            let step = position - from;
            let one_bar = step == self.length(bar);
            let another_bar = self.start_of(self.bar_at(position)) == position;
            if self.surely_starts(bar, from)
                && (one_bar || (!another_bar && PLAUSIBLE_STEP.contains(&step)))
            {
                self.measure(bar, step, "MC-500 step");
            }
        }
        self.bar_at(position)
    }

    /// Note that the MC-500 started playing.
    pub fn on_play(&mut self) {
        self.last_position = None;
    }

    /// Whether `position` is the start of `bar`, with every bar before it
    /// measured instead of assumed.
    fn surely_starts(&self, bar: u32, position: u32) -> bool {
        self.start_of(bar) == position && (1..bar).all(|b| self.measured.contains_key(&b))
    }

    /// Follow an update to LUNA's position display.
    pub fn on_display(&mut self, update: DigitUpdate, now: Instant) {
        if let Some((bar, length)) = self.playback.observe(update, now) {
            self.measure(bar, length, "LUNA playback");
        }
    }

    fn length(&self, bar: u32) -> u32 {
        self.measured.get(&bar).copied().unwrap_or(COMMON_TIME)
    }

    fn measure(&mut self, bar: u32, sixteenths: u32, source: &str) {
        match self.measured.insert(bar, sixteenths) {
            Some(before) if before != sixteenths => {
                info!(bar, before, sixteenths, source, "bar length changed; measuring the song again");
                self.measured = BTreeMap::from([(bar, sixteenths)]);
            }
            Some(_) => {}
            None if sixteenths == COMMON_TIME => debug!(bar, sixteenths, source, "bar measured"),
            None => info!(bar, sixteenths, source, "bar measured"),
        }
    }
}

/// Watches LUNA's display for bars played from beat to beat to their end.
#[derive(Debug, Default)]
struct PlaybackWatcher {
    display: PositionTracker,
    last: Option<Frame>,
    /// Highest tick shown since the bar began, to tell the beat's unit.
    top_tick: u32,
    /// The display is running forward, not parked or being nudged.
    running: bool,
}

/// One complete reading of the display.
#[derive(Debug, Clone, Copy)]
struct Frame {
    bar: u32,
    beat: u32,
    tick: u32,
    at: Instant,
}

impl PlaybackWatcher {
    /// Longest gap between readings while playing. LUNA updates about every
    /// 14 ms and the MIDI loop can hold updates for up to 50 ms.
    const MAX_GAP: Duration = Duration::from_millis(200);

    /// Returns `(bar, sixteenths)` when a bar has just played to its end.
    fn observe(&mut self, update: DigitUpdate, now: Instant) -> Option<(u32, u32)> {
        // LUNA writes a new position one digit at a time, lowest first, so
        // the digits agree with each other only just before the lowest
        // one changes again.
        let finished = if update.index == 0 { self.frame(now) } else { None };
        self.display.apply(update);
        let frame = finished?;
        let last = self.last.replace(frame);
        let Some(last) = last.filter(|l| frame.at - l.at <= Self::MAX_GAP) else {
            self.running = false;
            self.top_tick = frame.tick;
            return None;
        };

        if frame.bar == last.bar {
            self.top_tick = self.top_tick.max(frame.tick);
            let advanced = (frame.beat, frame.tick) > (last.beat, last.tick);
            let one_beat_at_most = frame.beat <= last.beat + 1;
            self.running = advanced && one_beat_at_most;
            return None;
        }

        let top_tick = std::mem::replace(&mut self.top_tick, frame.tick);
        let played_on = self.running && frame.bar == last.bar + 1 && frame.beat == 1;
        self.running = played_on;
        // A beat runs to 960 ticks for a quarter, 480 for an eighth…
        let beat = [240, 480, 960].into_iter().find(|ticks| top_tick < *ticks)?;
        let reached_the_end = last.tick >= beat * 3 / 4 && frame.tick <= beat / 4;
        (played_on && last.bar > 0 && last.beat > 0 && reached_the_end)
            .then_some((last.bar, last.beat * beat / TICKS_PER_SIXTEENTH))
    }

    fn frame(&self, at: Instant) -> Option<Frame> {
        Some(Frame {
            bar: self.display.known_bar()?,
            beat: self.display.current_beat(),
            tick: self.display.current_tick(),
            at,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcu::parse_cc_display;

    /// Positions a real MC-500mkII sent when stepped through a song with
    /// bar 15 in 7/4 and the rest in 4/4.
    const CAPTURED: [u32; 17] = [
        0, 16, 32, 48, 64, 80, 96, 112, 128, 144, 160, 176, 192, 208, 224, 252, 268,
    ];

    fn stepped(positions: &[u32]) -> SongBars {
        let mut song = SongBars::default();
        for p in positions {
            song.on_position(*p);
        }
        song
    }

    /// Writes positions to the display the way LUNA does.
    struct Luna {
        song: SongBars,
        shown: [u8; 10],
        now: Instant,
    }

    impl Luna {
        fn new() -> Self {
            Self { song: SongBars::default(), shown: [b' '; 10], now: Instant::now() }
        }

        fn show(&mut self, bar: u32, beat: u32, tick: u32) {
            self.now += Duration::from_millis(14);
            let text = format!("{bar:>3}{beat:>2}  {tick:03}");
            for (index, digit) in text.bytes().rev().enumerate() {
                if self.shown[index] != digit {
                    self.shown[index] = digit;
                    let cc = parse_cc_display(&[0xB0, 0x40 + index as u8, digit]).unwrap();
                    self.song.on_display(cc, self.now);
                }
            }
        }

        fn play(&mut self, bar: u32, beats: u32, ticks_per_beat: u32) {
            for beat in 1..=beats {
                for tick in (3..ticks_per_beat).step_by(27) {
                    self.show(bar, beat, tick);
                }
            }
        }
    }

    #[test]
    fn unmeasured_bars_are_common_time() {
        let song = SongBars::default();
        assert_eq!([0, 15, 16, 268].map(|p| song.bar_at(p)), [1, 1, 2, 17]);
        assert_eq!([0, 1, 2, 5].map(|b| song.start_of(b)), [0, 0, 16, 64]);
    }

    #[test]
    fn stepping_reports_each_bar_correctly_as_it_goes() {
        let mut song = SongBars::default();
        for (bar, start) in (1..).zip(CAPTURED) {
            assert_eq!(song.on_position(start), bar);
            assert_eq!(song.start_of(bar), start);
        }
        assert_eq!(song.bar_at(251), 15);
        assert_eq!(song.start_of(18), 284);
    }

    #[test]
    fn stepping_through_several_changes_keeps_the_count() {
        // 7/4, 3/4, 7/8, 5/4, 4/4: assuming 4/4 would end two bars out.
        let starts = [0, 28, 40, 54, 74, 90];
        let mut song = SongBars::default();
        for (bar, start) in (1..).zip(starts) {
            assert_eq!(song.on_position(start), bar);
        }
        // Back to the start and jump: the lengths are still known.
        assert_eq!(song.on_position(0), 1);
        assert_eq!(song.on_position(74), 5);
    }

    #[test]
    fn jumps_are_not_measured() {
        // 44 sixteenths from bar 1 is no bar line in 4/4, but is too far
        // to be one step.
        assert!(stepped(&[0, 44]).measured.is_empty());
        assert!(stepped(&[0, 32, 96]).measured.is_empty());
        // Dialling on from a jump: the bars jumped over aren't measured, so
        // there is no telling which bar this is.
        assert!(stepped(&[0, 268, 296]).measured.is_empty());
    }

    #[test]
    fn moves_within_a_bar_are_not_measured() {
        assert!(stepped(&[0, 4, 12, 30]).measured.is_empty());
    }

    #[test]
    fn stopping_partway_through_a_bar_is_not_measured() {
        let mut song = stepped(&[0, 16]);
        song.on_play();
        song.on_position(29);
        song.on_position(44);
        assert_eq!(song.measured, BTreeMap::from([(1, 16)]));
        song.on_position(16);
        song.on_position(44);
        assert_eq!(song.start_of(3), 44);
    }

    #[test]
    fn a_different_measurement_discards_the_old_song() {
        let mut song = stepped(&CAPTURED);
        song.on_position(0);
        song.on_position(12);
        assert_eq!(song.measured, BTreeMap::from([(1, 12)]));
    }

    #[test]
    fn playback_measures_each_bar_played_to_its_end() {
        let mut luna = Luna::new();
        for (bar, beats, unit) in [(9, 4, 960), (10, 7, 960), (11, 7, 480), (12, 3, 960), (13, 1, 960)] {
            luna.play(bar, beats, unit);
        }
        // Bar 13 hasn't finished.
        assert_eq!(luna.song.measured, BTreeMap::from([(9, 16), (10, 28), (11, 14), (12, 12)]));
    }

    #[test]
    fn playback_survives_digit_carries_and_two_digit_beats() {
        let mut luna = Luna::new();
        luna.play(99, 12, 960);
        luna.play(100, 4, 960);
        luna.play(101, 1, 960);
        assert_eq!(luna.song.measured, BTreeMap::from([(99, 48), (100, 16)]));
    }

    #[test]
    fn a_display_without_beats_is_not_measured() {
        let mut luna = Luna::new();
        for (bar, beat) in [(4, 0), (5, 1)] {
            for tick in (3..960).step_by(27) {
                luna.show(bar, beat, tick);
            }
        }
        assert!(luna.song.measured.is_empty(), "{:?}", luna.song.measured);
    }

    #[test]
    fn partial_bar_zero_is_not_measured() {
        let mut luna = Luna::new();
        for tick in (853..960).step_by(27) {
            luna.show(0, 4, tick);
        }
        luna.play(1, 4, 960);
        luna.play(2, 1, 960);
        assert_eq!(luna.song.measured, BTreeMap::from([(1, 16)]));
    }

    #[test]
    fn nudging_and_stopping_are_not_measured() {
        let mut luna = Luna::new();
        for bar in 1..20 {
            luna.show(bar, 1, 0);
        }
        // Stopped near the end of beat 2, then nudged to the next bar.
        luna.play(20, 2, 960);
        luna.now += Duration::from_secs(1);
        luna.show(21, 1, 0);
        luna.show(21, 1, 1);
        // Looping back while playing.
        luna.play(22, 2, 960);
        luna.play(5, 1, 960);
        assert!(luna.song.measured.is_empty(), "{:?}", luna.song.measured);
    }
}
