# Changelog

All notable changes to `midi-macro-bridge` will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## v0.4.2

### Highlights
- **Locate works in songs with changing time signatures.** The MC-500 sends its position in sixteenth notes, and the bridge used to assume every bar was 4/4, so LUNA could land on the wrong bar after a change. It now measures each bar's length as you work, when LUNA plays through it or when you step the MC-500 forward one bar at a time from bar 1. There is nothing to set up.
- The position sent back to the MC-500 when you stop uses the measured lengths too.

### Notes
- Bars not measured yet count as 4/4, so a jump past a time signature change can land on the wrong bar until that part has been played or stepped through.
- Nothing is saved. The bridge starts afresh when it restarts, and when a bar measures differently from before.
- Confirmed on an MC-500mkII with LUNA in a song with five 7/4 bars, by stepping. Measuring from LUNA playback was checked against a recorded session. Signatures counted in eighths have only been simulated.

## v0.4.1

Fix-only release for closed-loop locate and Play in LUNA projects whose bar 1 sits after the project start. LUNA creates these when it maps the project tempo to an audio file: bar 1 lands on the detected downbeat, leaving a partial bar 0 in front of it.

### Fixes
- Locate no longer stalls for 3 seconds, with Play and Stop queued behind it, when LUNA's playhead is in bar 0. Bar 0 is now treated as a real position.
- Play from bar 1 now starts at bar 1. It used to return to the start of the project, which could be ahead of bar 1 and leave the sequencer and LUNA out of sync.
- Locate no longer lands on the wrong bar after a return-to-zero. LUNA counts bar nudges from the last located bar rather than the displayed one, and the bridge now allows for that.
- Locate works straight after connecting, before LUNA has reported a position.

### Notes
- Play (MIDI Start) received while LUNA is already playing still restarts from the beginning of the project, not bar 1.
- If you stripe a sync track in one of these projects, it may need a short delay to line up. See "Striping a sync track" in the README.

## v0.4.0

### Highlights
- **Built-in HELP section** in the control interface ([#390](https://github.com/audiocontrol-org/audiocontrol/issues/390)): four collapsible cards covering bridge configuration and DAW setup for the three DAWs the bridge has been tested with — LUNA, Logic Pro, Ableton Live. The first card opens by default so first-time users see content on arrival.
- **Header help affordance** — small `?` button in the header (right cluster) smooth-scrolls to the HELP section. Mirrors the `Cmd-?` menu shortcut as a visible discoverable affordance.
- **macOS `Help` menu** with `Show Help` (`⌘?`) — scrolls the in-app web UI to the HELP section. Same pattern as `Cmd-,` → Preferences from v0.3.2. The Cmd-? accelerator brings the window to the front from a hidden state if needed.

### Notes
- Help content is intentionally lean for v0.4.0 — covers the three DAWs the bridge has been tested with. Adding more DAWs (Pro Tools, Cubase, Reaper, FL Studio, Bitwig) is a future scope item.
- Help section typography refined: prose constrained to ~70 characters wide for readability on wide viewports; numeric page-marker badges (01–04) flank each card title; numbered steps in body sit in a left gutter as amber markers; inline `<code>` no longer carries a heavy background tint.
- Headless / brew-services modes unchanged — the help section is web-UI-only and adds no dependencies for the headless paths.

## v0.3.3

Fix-only release. v0.3.0 through v0.3.2 shipped a regression that prevented the `.app` bundle from registering its virtual Mackie Control MIDI endpoint with CoreMIDI ([#391](https://github.com/audiocontrol-org/audiocontrol/issues/391) — `gui::run_window` blocked the main thread, and the MIDI initialization that followed in `main()` was unreachable for the lifetime of the process). The control interface UI worked, the bridge URL was written, but no MIDI passed through and no DAW could see the bridge.

If you installed v0.3.0–v0.3.2, drag-replace the `.app` from this release's `.dmg`. The brew install path was unaffected — `brew install midi-macro-bridge` runs the headless binary which never entered the broken GUI code path.

The MIDI loop now runs on a background thread spawned before the GUI event loop blocks the main thread. AppKit requires the GUI on the main thread; CoreMIDI does not.

## v0.3.2

### Fixes
- Window menu now has `Show Main Window` (Cmd-1) to re-open the window after closing — previously, the only path was the macOS status bar item ([#383](https://github.com/audiocontrol-org/audiocontrol/issues/383)).
- `MIDI Macro Bridge → Preferences...` (Cmd-,) now scrolls the in-app web UI to the configuration section instead of opening an unstyled `/api/config-form` browser tab. If the window is hidden, Cmd-, also brings it back ([#384](https://github.com/audiocontrol-org/audiocontrol/issues/384)).

## v0.3.1

Fix-only release. v0.3.0's `.dmg` shipped with the v0.2.0-flavored placeholder app icon instead of the new branded "M" glyph (#382 — `package-dmg.sh` reused a stale `MidiMacroBridge.app` from a prior staging run, silently dropping the icon change). v0.3.1 ships the same code as v0.3.0 with the correct branded icon embedded in the `.dmg`.

If you installed v0.3.0, drag-replace the `.app` from this release's `.dmg` (or `brew upgrade midi-macro-bridge` — the brew install path was already shipping the new icon since brew installs the binary, not the `.app` bundle).

`package-dmg.sh` no longer reuses a stale `.app`; it now rebuilds the bundle every release. Same principle as the silent-stale-output fix in v0.3.0 (#379).

## v0.3.0

### Highlights
- **macOS app polish**: persistent menubar status bar icon, single-instance lock (second launch focuses the existing window), proper macOS app menubar with Cmd-Q / Cmd-W / Cmd-, accelerators and a native About panel.
- **Brand mark**: pixel-grid "M" glyph mirroring the audiocontrol.org family — phosphor amber on warm-ink, 2×2-pixel cells on a centered grid. Replaces the Phase 7 placeholder icon. New status bar icon is a macOS template image (auto-tinted by the system per menubar appearance).
- **Web UI cleanup**: removed the HALT button (bad hold-to-confirm UX, redundant in v0.2.0+ where window-close already triggers graceful shutdown). The `POST /api/halt` route remains as an undocumented curl escape hatch.
- **Version string**: web UI now reads from `CARGO_PKG_VERSION` at server startup instead of the hardcoded `v1.0` literal.
- **Tooling fix**: `update-homebrew-formula.sh` now does structure-aware sha256 substitution and fails loudly if it can't match — previously silently shipped stale SHAs on subsequent releases.

### Notes
- The window now hides on close instead of exiting. Use the status bar icon's "Quit" or Cmd-Q to fully exit.
- Headless / brew-services modes unchanged — status bar icon, single-instance, and menubar are macOS GUI-only.
- Subsumes the originally-planned v0.2.1; Phase 9 fixes ship as part of this release.

## v0.2.0

### Highlights
- macOS `.app` distribution via signed + notarized `.dmg`.
- Native AppKit window via `wry` + `tao` hosts the existing web UI — feels like a real Mac app, not a browser tab.
- New `--gui` and `--no-gui` flags; bundle context auto-detected.
- Reuses midi-server's macOS code-signing infrastructure (no duplication).

### Notes
- The `.app` is interactive-launch-only by design. For daemon / always-on use, the Homebrew + `brew services` install path remains.
- Linux + Windows GUI is supported by `wry` but out of scope for this release.
- v0.2.0 ships a placeholder app icon; a real icon is planned for a later release.

## v0.1.0

First public release.

### Highlights
- macOS Apple Silicon and Linux x86_64 binary tarballs.
- Homebrew tap (`audiocontrol-org/audiocontrol`).
- Opt-in launchd / systemd service templates.
- OS-conventional config + state paths under `audiocontrol/midi-macro-bridge/`.

### Phases included (from feature midi-macro-bridge in the audiocontrol monorepo)
- Phase 1–2: MC-500 → LUNA transport bridge.
- Phase 3–4: MCU transport with closed-loop locate.
- Phase 5: LCXL3 multi-input + Ableton compat.
- Phase 6: Embedded web control interface (`http://127.0.0.1:8765`).
- Phase 8a: SSE-driven live status.
- Phase 9: LCXL3 DAW Mixer + plug-in control.
- Phase 10 (scaffolding): Page-aware V-pot mapping.

### Known limitations
- Binaries are unsigned. macOS users may need the quarantine workaround.
- LUNA does not accept Song Position Pointer; absolute locate to LUNA isn't possible.
- Linux: midir's virtual MCU endpoints have ephemeral UniqueIDs.
