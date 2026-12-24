#!/bin/sh
# ~/projects/kumo/waybar-front/toggle.sh
# Toggle the Kumo GTK4 popup from the Waybar date pill.
"$HOME/.config/waybar/scripts/close-menus.sh" kumo
exec "$HOME/projects/kumo/waybar-front/target/release/kumo-front" "$@"
