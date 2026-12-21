#!/usr/bin/env bash
# waybar-front/dev.sh [start|stop|restart|status|logs]
# Builds and runs the frontend in the background with `cargo run` (started
# automatically when you enter the dev shell). Safe to call again: it won't
# start a second copy.
#   log: .run/front.log

cd "$(dirname "$0")" || exit 1
RUN=.run; PID="$RUN/front.pid"; LOG="$RUN/front.log"
mkdir -p "$RUN"

running() { [ -f "$PID" ] && kill -0 "$(cat "$PID")" 2>/dev/null; }

start() {
    if running; then echo "frontend: running (pid $(cat "$PID"), log $LOG)"; return; fi
    if [ ! -f Cargo.toml ]; then echo "frontend: no Cargo.toml yet, nothing to start"; return; fi
    # own session, so stop can kill `cargo run` and the app it spawns
    setsid -f bash -c "echo \$\$ > '$PID'; exec cargo run" >"$LOG" 2>&1 </dev/null
    sleep 0.2
    echo "frontend: started 'cargo run' (log $LOG)"
}

stop() {
    if running; then kill -- -"$(cat "$PID")" 2>/dev/null; echo "frontend: stopped"; fi
    rm -f "$PID"
}

case "${1:-start}" in
    start)   start ;;
    stop)    stop ;;
    restart) stop; sleep 0.3; start ;;
    status)  if running; then echo "frontend: running (pid $(cat "$PID"))"; else echo "frontend: stopped"; fi ;;
    logs)    tail -f "$LOG" ;;
    *)       echo "usage: $0 [start|stop|restart|status|logs]"; exit 1 ;;
esac
