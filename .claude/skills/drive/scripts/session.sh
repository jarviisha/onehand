#!/usr/bin/env bash
# Start or stop onehand in a headless sway session of its own.
#
#   session.sh up [BIN]   seed the data root once, start sway and the app
#   session.sh restart [BIN]
#                         stop the app only, wipe tasks and conversations,
#                         reset the project and the workspace, start the app
#                         again
#   session.sh palette light|dark [BIN]
#                         draw the app light or dark: the choice is read at
#                         boot, so the app starts again, its data kept
#   session.sh down       stop the app, the held keyboard and sway, and
#                         forget the binary
#
# A BIN given to up, restart or palette is kept for the commands after it,
# until down; with none given and none kept, it is the repo's
# target/debug/onehand.
#
# Everything lives under $DRIVE_ROOT (default /tmp/onehand-drive). Processes
# are stopped by the pids written there, never by name: the person's own
# onehand runs under the same name.
set -euo pipefail
root=${DRIVE_ROOT:-/tmp/onehand-drive}
here=$(cd "$(dirname "$0")" && pwd)
repo=$(git -C "$here" rev-parse --show-toplevel)
run=/run/user/$(id -u)
mkdir -p "$root"

usage() { sed -n '2,21p' "$0"; exit 2; }

sway_sock() { echo "$run/sway-ipc.$(id -u).$(cat "$root/sway.pid").sock"; }

stop() { # stop pid-file $1: TERM, then KILL if it is still there
    [ -f "$root/$1" ] || return 0
    local pid; pid=$(cat "$root/$1")
    kill "$pid" 2>/dev/null || true
    for _ in 1 2 3 4 5 6; do kill -0 "$pid" 2>/dev/null || break; sleep 0.5; done
    kill -9 "$pid" 2>/dev/null || true
    rm -f "$root/$1"
}

seed() {
    if [ ! -e "$root/home/config.toml" ]; then
        mkdir -p "$root/home" "$root/proj"
        git -C "$root/proj" init -q -b main
        printf '# demo\n' >"$root/proj/README.md"
        git -C "$root/proj" add README.md
        git -C "$root/proj" -c user.name=drive -c user.email=drive@localhost commit -qm init
        cat >"$root/home/config.toml" <<TOML
[[agents]]
name = "Mock Work"
command = "node"
args = ["$here/mock_work_agent.js"]

[[agents]]
name = "Mock UI"
command = "node"
args = ["$repo/crates/core/examples/mock_ui_agent.js"]
TOML
    fi
    [ -e "$root/home/workspaces/drive" ] || seed_workspace
}

# The workspace as seeded: `proj` alone, so a restart drops the worktrees and
# folders a run or a second launch added. With no workspace it can read, the
# app opens the folder it starts in, which is the person's own repository.
seed_workspace() {
    rm -rf "$root/home/projects" "$root/home/workspaces"
    mkdir -p "$root/home/projects/d0000001" "$root/home/workspaces/drive"
    cat >"$root/home/projects/d0000001/project.toml" <<TOML
id = "d0000001"
name = "proj"
path = "$root/proj"
check = "true"
TOML
    cat >"$root/home/workspaces/drive/onehand-workspace.toml" <<TOML
name = "Drive"
active = "id:d0000001"

[[projects]]
id = "d0000001"
path = "$root/proj"
TOML
    printf 'workspaces = ["drive"]\n' >"$root/home/state.toml"
}

build_pointer() {
    [ "$root/vpclick" -nt "$here/vpclick.c" ] && return 0
    wayland-scanner client-header "$here/virtual-pointer.xml" "$root/virtual-pointer.h"
    wayland-scanner private-code "$here/virtual-pointer.xml" "$root/virtual-pointer.c"
    gcc -O1 -I"$root" -o "$root/vpclick" "$here/vpclick.c" "$root/virtual-pointer.c" -lwayland-client
}

start_sway() {
    if [ -f "$root/sway.pid" ] && kill -0 "$(cat "$root/sway.pid")" 2>/dev/null; then return 0; fi
    printf 'output HEADLESS-1 resolution 1600x1000\ndefault_border none\n' >"$root/sway.conf"
    local before; before=$(ls "$run" | grep -E '^wayland-[0-9]+$' || true)
    env -u WAYLAND_DISPLAY -u DISPLAY WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 \
        WLR_RENDERER=pixman sway -c "$root/sway.conf" >"$root/sway.log" 2>&1 &
    echo $! >"$root/sway.pid"
    for _ in $(seq 20); do
        local now; now=$(ls "$run" | grep -E '^wayland-[0-9]+$' || true)
        local new; new=$(comm -13 <(echo "$before" | sort) <(echo "$now" | sort) | head -1)
        if [ -n "$new" ]; then echo "$new" >"$root/display"; return 0; fi
        sleep 0.25
    done
    echo "sway did not come up; see $root/sway.log" >&2; exit 1
}

# A keyboard that stays for the whole session. GPUI on Wayland counts its
# window active only while it holds keyboard focus, and the headless seat has
# no keyboard but the one each `wtype` makes and drops: with none between them
# the window is never active, toasts never hide (their clock waits for an
# active window) and the first key of a `wtype` can land before focus does.
hold_keyboard() {
    if [ -f "$root/keyboard.pid" ] && kill -0 "$(cat "$root/keyboard.pid")" 2>/dev/null; then return 0; fi
    # A loop, because wtype's sleep tops out near 71 minutes; in a session of
    # its own, so a stop ends the loop and the wtype it is waiting on at once.
    WAYLAND_DISPLAY="$(cat "$root/display")" \
        setsid bash -c 'while :; do wtype -s 3600000; done' >/dev/null 2>&1 &
    echo $! >"$root/keyboard.pid"
}

drop_keyboard() {
    [ -f "$root/keyboard.pid" ] || return 0
    kill -- -"$(cat "$root/keyboard.pid")" 2>/dev/null || true
    rm -f "$root/keyboard.pid"
}

# The binary to run: the one given, kept for the commands after it once it
# is there; else the one kept; else the repo's debug build. Said by its
# path, before anything starts, when it is not there.
take_bin() {
    bin=${1:+$(realpath -m "$1")}
    bin=${bin:-$(cat "$root/bin" 2>/dev/null || echo "$repo/target/debug/onehand")}
    [ -x "$bin" ] || { echo "no onehand binary at $bin" >&2; exit 1; }
    if [ -n "${1:-}" ]; then echo "$bin" >"$root/bin"; fi
}

need_sway() {
    if ! { [ -f "$root/sway.pid" ] && kill -0 "$(cat "$root/sway.pid")" 2>/dev/null; }; then
        echo "the session's sway is not running; start it with: session.sh up" >&2; exit 1
    fi
}

start_app() {
    need_sway
    # `cd` on its own line: with `cd … && app &`, the whole list goes to the
    # background and `$!` is a shell, not the app, so a stop misses the app.
    (
        cd "$repo"
        env -u DISPLAY RUST_BACKTRACE=1 WAYLAND_DISPLAY="$(cat "$root/display")" \
            ONEHAND_CONFIG_DIR="$root/home" ONEHAND_TELEGRAM_TOKEN= "$bin" >"$root/app.log" 2>&1 &
        echo $! >"$root/app.pid"
    )
    local sock; sock=$(sway_sock)
    for _ in $(seq 60); do
        swaymsg -s "$sock" -t get_tree 2>/dev/null | grep -q '"app_id": "onehand"' && return 0
        kill -0 "$(cat "$root/app.pid")" 2>/dev/null ||
            { echo "onehand exited before its window showed; the end of its log:" >&2; tail -5 "$root/app.log" >&2; exit 1; }
        sleep 0.5
    done
    echo "no onehand window; see $root/app.log" >&2; exit 1
}

case ${1:-} in
    # A fresh keyboard here too, for `restart`'s reason below: `up` over a
    # running session would otherwise start the app on the held one.
    up)
        take_bin "${2:-}"; seed; build_pointer; start_sway
        # The wide size, whatever an earlier session left the output at.
        swaymsg -s "$(sway_sock)" output HEADLESS-1 mode 1600x1000 >/dev/null
        echo "1600 1000" >"$root/size"
        stop app.pid; drop_keyboard; hold_keyboard; start_app ;;
    palette)
        case ${2:-} in light | dark) ;; *) usage ;; esac
        need_sway
        take_bin "${3:-}"
        cfg=$root/home/config.toml
        # Written beside and moved, so the app never boots on half a file;
        # first in the file, so it is a top-level key, not a table's, and any
        # top-level one before the first table, however spaced, dropped. It does
        # not read a multi-line array's line starting with `[`, nor a quoted key.
        trap 'rm -f "$cfg.tmp"' EXIT
        { printf 'appearance = "%s"\n' "$2"
          awk '/^[[:space:]]*\[/ { t = 1 } t || !/^[[:space:]]*appearance[[:space:]]*=/' "$cfg"
        } >"$cfg.tmp"
        mv "$cfg.tmp" "$cfg"
        stop app.pid
        # A fresh keyboard, for the reason `restart` gives below.
        drop_keyboard
        hold_keyboard
        start_app ;;
    restart)
        need_sway
        take_bin "${2:-}"
        stop app.pid
        rm -rf "$root/home/tasks" "$root/home/conversations"
        # What runs left in the project: worktrees, their branches, step marks.
        git -C "$root/proj" worktree list --porcelain | sed -n 's/^worktree //p' | tail -n +2 |
            while read -r wt; do git -C "$root/proj" worktree remove --force "$wt"; done
        git -C "$root/proj" checkout -q -f main
        git -C "$root/proj" reset -q --hard "$(git -C "$root/proj" rev-list --max-parents=0 main)"
        git -C "$root/proj" for-each-ref --format='%(refname)' refs/heads refs/onehand |
            { grep -vx refs/heads/main || true; } | while read -r ref; do git -C "$root/proj" update-ref -d "$ref"; done
        git -C "$root/proj" clean -qfd
        seed_workspace
        # A fresh keyboard, not the held one: once a `wtype` has come and
        # gone, the seat sends a new client its modifiers before any keymap,
        # and gpui panics on that (`keymap_state.unwrap()` in its Wayland
        # client). A keyboard made now is the seat's again, keymap and all.
        drop_keyboard
        hold_keyboard
        start_app ;;
    down) stop app.pid; drop_keyboard; stop sway.pid; rm -f "$root/bin" ;;
    *) usage ;;
esac
