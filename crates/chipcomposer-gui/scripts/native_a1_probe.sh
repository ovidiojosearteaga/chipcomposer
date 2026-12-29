#!/usr/bin/env bash
# Reproducible native A1 focus/keyboard/modal probe procedure for KDE Plasma
# Wayland/XWayland (DISPLAY=:1 in the reference environment).
#
# This script builds and runs the test-only `native_a1_probe` eframe example,
# drives the real XWayland window with a tiny X11 input helper, and checks the
# probe's JSONL log. It does not install packages and does not modify projects.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../../.." && pwd)"
cd "$REPO_ROOT"

DISPLAY="${DISPLAY:-:1}"
export DISPLAY
OUT_DIR="${CHIPCOMPOSER_A1_OUT_DIR:-/tmp/chipcomposer-a1-native}"
mkdir -p "$OUT_DIR"

PROBE_NAME="ChipComposer A1 Probe"
TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/target}"
PROBE_BIN="$TARGET_DIR/debug/examples/native_a1_probe"
XTEST="$OUT_DIR/a1_xtest"
PCM_STATS="$OUT_DIR/a1_pcm_stats"
AUDIO_DEVICE_SET=0
AUDIO_DEVICE_VALUE=""
if [[ -n "${CHIPCOMPOSER_A1_PROBE_AUDIO_DEVICE+x}" ]]; then
    AUDIO_DEVICE_SET=1
    AUDIO_DEVICE_VALUE="${CHIPCOMPOSER_A1_PROBE_AUDIO_DEVICE}"
fi

PROBE_PID=""
cleanup() {
    if [[ -n "${PAREC_PID:-}" ]] && kill -0 "$PAREC_PID" 2>/dev/null; then
        kill "$PAREC_PID" 2>/dev/null || true
        wait "$PAREC_PID" 2>/dev/null || true
    fi
    if [[ -n "$PROBE_PID" ]] && kill -0 "$PROBE_PID" 2>/dev/null; then
        kill "$PROBE_PID" 2>/dev/null || true
        wait "$PROBE_PID" 2>/dev/null || true
    fi
    qdbus6 org.kde.KWin /KWin showDesktop false >/dev/null 2>&1 || true
}
trap cleanup EXIT

fail() {
    echo "FAIL: $*" >&2
    echo "logs: $OUT_DIR" >&2
    exit 1
}

# wait_line_has_all <file> <timeout_seconds> <substring>...
wait_line_has_all() {
    local file="$1" timeout="$2"
    shift 2
    local attempts=$((timeout * 10))
    local i line pattern ok
    for ((i = 0; i < attempts; i++)); do
        if [[ -f "$file" ]]; then
            while IFS= read -r line; do
                ok=1
                for pattern in "$@"; do
                    if [[ "$line" != *"$pattern"* ]]; then
                        ok=0
                        break
                    fi
                done
                if [[ "$ok" -eq 1 ]]; then
                    return 0
                fi
            done < "$file"
        fi
        sleep 0.1
    done
    return 1
}

line_has_all() {
    local file="$1"
    shift
    local line pattern ok
    [[ -f "$file" ]] || return 1
    while IFS= read -r line; do
        ok=1
        for pattern in "$@"; do
            if [[ "$line" != *"$pattern"* ]]; then
                ok=0
                break
            fi
        done
        if [[ "$ok" -eq 1 ]]; then
            return 0
        fi
    done < "$file"
    return 1
}

stop_probe() {
    if [[ -n "$PROBE_PID" ]] && kill -0 "$PROBE_PID" 2>/dev/null; then
        kill -TERM "$PROBE_PID" 2>/dev/null || true
        wait "$PROBE_PID" 2>/dev/null || true
    fi
    PROBE_PID=""
}

start_probe() {
    local log="$1" seed="$2" duration_ms="$3" audio_mode="${4:-none}"
    rm -f "$log"
    local -a audio_env=( -u CHIPCOMPOSER_A1_PROBE_AUDIO_DEVICE )
    if [[ "$audio_mode" == "audio" ]]; then
        audio_env=( "CHIPCOMPOSER_A1_PROBE_AUDIO_DEVICE=$AUDIO_DEVICE_VALUE" )
    fi
    env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET \
        "${audio_env[@]}" \
        DISPLAY="$DISPLAY" \
        XDG_SESSION_TYPE=x11 \
        CHIPCOMPOSER_A1_PROBE_LOG="$log" \
        CHIPCOMPOSER_A1_PROBE_SEED="$seed" \
        CHIPCOMPOSER_A1_PROBE_DURATION_MS="$duration_ms" \
        CHIPCOMPOSER_A1_PROBE_HEARTBEAT_MS=250 \
        "$PROBE_BIN" \
        >"$OUT_DIR/probe.stdout" 2>"$OUT_DIR/probe.stderr" &
    PROBE_PID=$!
}

wait_window_ready() {
    local log="$1" seed_pattern="$2"
    local i
    for ((i = 0; i < 120; i++)); do
        if "$XTEST" rect "$PROBE_NAME" >/dev/null 2>&1; then
            "$XTEST" focus "$PROBE_NAME" >/dev/null 2>&1 || true
            break
        fi
        if ! kill -0 "$PROBE_PID" 2>/dev/null; then
            fail "probe exited early; stderr: $(cat "$OUT_DIR/probe.stderr" 2>/dev/null || true)"
        fi
        sleep 0.1
    done
    if ! wait_line_has_all "$log" 12 \
        '"event":"frame"' \
        '"input_focused":true' \
        '"viewport_focused":true' \
        '"window_focused":true' \
        "$seed_pattern"; then
        fail "window/probe did not become focused/ready (need $seed_pattern)"
    fi
}

echo "[native_a1_probe] building example"
cargo build -p chipcomposer-gui --example native_a1_probe --locked
echo "[native_a1_probe] compiling X11 input helper and PCM stats helper"
cc -O2 -Wall -Wextra -o "$XTEST" \
    "$REPO_ROOT/crates/chipcomposer-gui/scripts/a1_xtest.c" -lX11
rustc -O -o "$PCM_STATS" \
    "$REPO_ROOT/crates/chipcomposer-gui/scripts/a1_pcm_stats.rs"

qdbus6 org.kde.KWin /KWin showDesktop false >/dev/null 2>&1 || true
sleep 0.2

echo "[native_a1_probe] scenario 1: native focus loss/return, held key, entry, drag, modal-free shortcut"
FOCUS_LOG="$OUT_DIR/focus.jsonl"
start_probe "$FOCUS_LOG" "transient" 12000
wait_window_ready "$FOCUS_LOG" '"tracker_entry":"C-"'

# Seed check: partial entry, piano drag, physical piano mode were visible.
if ! line_has_all "$FOCUS_LOG" \
    '"event":"frame"' \
    '"physical_piano_mode":true' \
    '"audition_physical_keys":true' \
    '"tracker_entry":"C-"' \
    '"piano_drag":true' \
    '"held_physical_keys":0'; then
    fail "seeded transient state not observed in focus log"
fi

# Real X11 keydown through winit/egui produces held physical-key state.
"$XTEST" key z down
if ! wait_line_has_all "$FOCUS_LOG" 5 '"held_physical_keys":1'; then
    fail "native keydown did not produce held_physical_keys=1"
fi
sleep 0.2

# Native OS minimization deactivates/hides the window. eframe runs only
# `App::logic` here, which must still clear held keys/partial entry/drag.
"$XTEST" minimize "$PROBE_NAME"
if ! wait_line_has_all "$FOCUS_LOG" 8 \
    '"window_focused":false' \
    '"held_physical_keys":0' \
    '"tracker_entry":null' \
    '"piano_drag":false' \
    'Window focus lost'; then
    fail "native window minimization/deactivation did not clear held key/entry/drag"
fi

# Restore app focus; the gain transition must be observed and quarantined.
"$XTEST" restore "$PROBE_NAME"
if ! wait_line_has_all "$FOCUS_LOG" 8 \
    '"event":"frame"' \
    '"window_focused":true' \
    '"focus_transition_guard":true' \
    'Window focus lost'; then
    fail "native focus return transition guard was not observed"
fi
sleep 0.5

# A stale key release is harmless after cleanup.
"$XTEST" key z up
if ! wait_line_has_all "$FOCUS_LOG" 5 \
    '"event":"input"' \
    '"key":"Z"' \
    '"pressed":false' \
    '"held_physical_keys":0'; then
    fail "stale key release after focus return was not observed/ignored"
fi

# A fresh physical key press after focus return is accepted; a second press
# without release is marked repeat=true by egui and must not enter again.
"$XTEST" key z down
if ! wait_line_has_all "$FOCUS_LOG" 5 \
    '"event":"input"' \
    '"key":"Z"' \
    '"pressed":true' \
    '"repeat":false' \
    '"held_physical_keys":1'; then
    fail "fresh key press after focus return was not accepted/held"
fi
"$XTEST" key z down
if ! wait_line_has_all "$FOCUS_LOG" 5 \
    '"event":"input"' \
    '"key":"Z"' \
    '"pressed":true' \
    '"repeat":true' \
    '"held_physical_keys":1'; then
    fail "repeat key press after focus return was not observed/ignored"
fi
if line_has_all "$FOCUS_LOG" \
    '"event":"input"' \
    '"repeat":true' \
    '"revision":3'; then
    fail "repeat key press mutated the project"
fi
"$XTEST" key z up
if ! wait_line_has_all "$FOCUS_LOG" 5 \
    '"event":"input"' \
    '"key":"Z"' \
    '"pressed":false' \
    '"held_physical_keys":0'; then
    fail "key release after focus return did not clear held state"
fi

# After the transition frame, normal shortcut dispatch resumes.
"$XTEST" combo Control_L 4
if ! wait_line_has_all "$FOCUS_LOG" 5 \
    '"event":"input"' \
    '"key":"Num4"' \
    '"ctrl":true' \
    '"mode":"Arrange"'; then
    fail "normal shortcut dispatch did not resume after focus return"
fi
stop_probe

echo "[native_a1_probe] scenario 2: modal shortcut blocking"
qdbus6 org.kde.KWin /KWin showDesktop false >/dev/null 2>&1 || true
sleep 0.2
MODAL_LOG="$OUT_DIR/modal.jsonl"
start_probe "$MODAL_LOG" "modal:job_center" 8000
wait_window_ready "$MODAL_LOG" '"show_job_center":true'
"$XTEST" combo Control_L 4
if ! wait_line_has_all "$MODAL_LOG" 5 \
    '"event":"input"' \
    '"key":"Num4"' \
    '"ctrl":true' \
    '"show_job_center":true' \
    '"mode":"Compose"'; then
    fail "Ctrl+4 key event with modal-blocked state not observed"
fi
sleep 0.4
if grep -qF '"mode":"Arrange"' "$MODAL_LOG"; then
    fail "global shortcut executed behind an open job-center modal"
fi
stop_probe

qdbus6 org.kde.KWin /KWin showDesktop false >/dev/null 2>&1 || true

AUDIO_LOG="$OUT_DIR/audio.jsonl"
AUDIO_RAW="$OUT_DIR/audio_preview.raw"
PCM_STATS_LOG="$OUT_DIR/pcm_stats.txt"
if [[ "$AUDIO_DEVICE_SET" -eq 1 ]]; then
    echo "[native_a1_probe] scenario 3: real CPAL preview audio and native focus-loss silence"
    sleep 0.2
    start_probe "$AUDIO_LOG" "transient" 20000 audio
    wait_window_ready "$AUDIO_LOG" '"audition_physical_keys":true'
    if ! wait_line_has_all "$AUDIO_LOG" 12 \
        '"event":"audio_ready"' \
        '"playback_controller_label":"CPAL"' \
        '"playback_has_controller":true' \
        '"playback_device_status":"Ready"'; then
        fail "real CPAL controller did not become ready for audio scenario"
    fi
    sleep 0.3
    rm -f "$AUDIO_RAW" "$PCM_STATS_LOG"
    PAREC_PID=""
    if command -v parec >/dev/null 2>&1 && command -v pactl >/dev/null 2>&1; then
        DEFAULT_SINK="$(pactl get-default-sink 2>/dev/null || true)"
        if [[ -n "$DEFAULT_SINK" ]]; then
            MONITOR="${DEFAULT_SINK}.monitor"
            parec --device="$MONITOR" --format=s16le --rate=48000 --channels=1 \
                >"$AUDIO_RAW" 2>"$OUT_DIR/parec.stderr" &
            PAREC_PID=$!
            sleep 0.5
        fi
    fi
    # Ensure the probe is the active X11 client immediately before key input
    # (background focus changes can otherwise steal focus during setup).
    "$XTEST" focus "$PROBE_NAME" >/dev/null 2>&1 || true
    sleep 0.4
    "$XTEST" key z down
    if ! wait_line_has_all "$AUDIO_LOG" 5 \
        '"event":"input"' \
        '"key":"Z"' \
        '"pressed":true' \
        '"preview_active_channel_count":1' \
        '"preview_active_channels":["Pulse1"]' \
        '"preview_note_submit_count":1'; then
        # Retry once after an explicit focus restore if KWin focus was stolen.
        "$XTEST" focus "$PROBE_NAME" >/dev/null 2>&1 || true
        sleep 0.4
        "$XTEST" key z down
        if ! wait_line_has_all "$AUDIO_LOG" 5 \
            '"event":"input"' \
            '"key":"Z"' \
            '"pressed":true' \
            '"preview_active_channel_count":1' \
            '"preview_active_channels":["Pulse1"]' \
            '"preview_note_submit_count":1'; then
            fail "real CPAL preview note was not active after physical key press"
        fi
    fi
    # Hold the physical key so the preview remains audible before focus loss.
    sleep 0.8
    "$XTEST" minimize "$PROBE_NAME"
    if ! wait_line_has_all "$AUDIO_LOG" 8 \
        '"window_focused":false' \
        '"held_physical_keys":0' \
        '"preview_active_channel_count":0' \
        '"preview_stop_submit_count":1' \
        'Window focus lost'; then
        fail "native focus loss did not stop active CPAL preview"
    fi
    sleep 1.2
    if [[ -n "$PAREC_PID" ]]; then
        kill -TERM "$PAREC_PID" 2>/dev/null || true
        wait "$PAREC_PID" 2>/dev/null || true
        PAREC_PID=""
        if [[ ! -s "$AUDIO_RAW" ]]; then
            fail "PulseAudio monitor capture produced no PCM data"
        fi
        if ! "$PCM_STATS" "$AUDIO_RAW" 48000 300 500 | tee "$PCM_STATS_LOG"; then
            fail "captured PCM did not prove held-preview signal and focus-loss silence"
        fi
    else
        echo "[native_a1_probe] note: parec/pactl unavailable; skipped PCM monitor capture"
    fi
    "$XTEST" key z up || true
    "$XTEST" restore "$PROBE_NAME" >/dev/null 2>&1 || true
    stop_probe
    echo "[native_a1_probe] audio log: $AUDIO_LOG"
    if [[ -s "$AUDIO_RAW" ]]; then
        echo "[native_a1_probe] audio raw: $AUDIO_RAW"
        echo "[native_a1_probe] pcm stats: $PCM_STATS_LOG"
    fi
else
    echo "[native_a1_probe] note: set CHIPCOMPOSER_A1_PROBE_AUDIO_DEVICE (e.g. 'PulseAudio Sound Server' or 'default') to run real CPAL preview/audio capture scenario"
fi

echo "[native_a1_probe] PASS"
echo "[native_a1_probe] focus log: $FOCUS_LOG"
echo "[native_a1_probe] modal log: $MODAL_LOG"
