#!/usr/bin/env bash
# backend/dev.sh [start|stop|restart|status|logs]
# Runs the Go server in the background (started automatically when you
# enter the dev shell). Safe to call again: it won't start a second copy.
#   main package: ./cmd/server if it exists, else the folder itself
#   log: .run/server.log

cd "$(dirname "$0")" || exit 1
RUN=.run; PID="$RUN/server.pid"; LOG="$RUN/server.log"
mkdir -p "$RUN"

running() { [ -f "$PID" ] && kill -0 "$(cat "$PID")" 2>/dev/null; }

target() {
    if [ -d cmd/server ]; then echo ./cmd/server
    elif grep -qs '^package main' ./*.go; then echo .
    fi
}

start() {
    if running; then echo "backend: running (pid $(cat "$PID"), log $LOG)"; return; fi
    local t; t=$(target)
    if [ -z "$t" ]; then echo "backend: no main package yet (cmd/server or main.go), nothing to start"; return; fi
    # own session, so stop can kill `go run` and the server binary it spawns
    setsid -f bash -c "echo \$\$ > '$PID'; exec go run $t" >"$LOG" 2>&1 </dev/null
    sleep 0.2
    echo "backend: started 'go run $t' (log $LOG)"
}

stop() {
    if running; then kill -- -"$(cat "$PID")" 2>/dev/null; echo "backend: stopped"; fi
    rm -f "$PID"
}

case "${1:-start}" in
    start)   start ;;
    stop)    stop ;;
    restart) stop; sleep 0.3; start ;;
    status)  if running; then echo "backend: running (pid $(cat "$PID"))"; else echo "backend: stopped"; fi ;;
    logs)    tail -f "$LOG" ;;
    *)       echo "usage: $0 [start|stop|restart|status|logs]"; exit 1 ;;
esac
