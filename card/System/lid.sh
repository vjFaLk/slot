#!/bin/sh
set -u

SD="${SLOT_ROOT:-/mnt/sdcard}"
PSY="${AGS_PSY:-/sys/class/power_supply/axp2202-battery}"
TRACE="${AGS_TRACE:-$SD/Logs/ags-shutdown-trace.log}"
CLOSED="${AGS_LID_CLOSED:-/run/slot-lid.closed}"
MUSIC="${AGS_MUSIC_BEAT:-/run/slot-music.playing}"
MUSIC_FRESH="${AGS_MUSIC_FRESH:-30}"
UPTIME="${AGS_UPTIME:-/proc/uptime}"
INTERVAL="${AGS_LID_INTERVAL:-5}"
GRACE="${AGS_LID_GRACE:-60}"
RMMOD="${AGS_RMMOD:-rmmod}"
SYNC="${AGS_SYNC:-sync}"
POWEROFF="${AGS_POWEROFF:-poweroff}"
SLEEP="${AGS_SLEEP:-sleep}"
WIFI_WAIT="${AGS_WIFI_WAIT:-5}"

now() {
	read -r up _ < "$UPTIME" 2>/dev/null || up=0
	echo "${up%%.*}"
}

music_playing() {
	beat="$(cat "$MUSIC" 2>/dev/null)"
	case "$beat" in
	"" | *[!0-9]*) return 1 ;;
	esac
	age=$(($1 - beat))
	[ "$age" -ge 0 ] && [ "$age" -lt "$MUSIC_FRESH" ]
}

unload_wifi() {
	$RMMOD 8821cs 2>/dev/null &
	waited=0
	while kill -0 $! 2>/dev/null && [ "$waited" -lt "$WIFI_WAIT" ]; do
		$SLEEP 1
		waited=$((waited + 1))
	done
}

power_off() {
	echo "$(date +%s) lid: closed ${1}s and slot has not powered off, powering off" >> "$TRACE" 2>/dev/null
	$SYNC
	unload_wifi
	$SYNC
	$POWEROFF
}

check() {
	if [ "$(cat "$PSY/hallkey" 2>/dev/null)" != 0 ]; then
		rm -f "$CLOSED"
		return 1
	fi
	t="$(now)"
	if music_playing "$t"; then
		echo "$t" > "$CLOSED"
		return 1
	fi
	if [ ! -s "$CLOSED" ]; then
		echo "$t" > "$CLOSED"
		return 1
	fi
	shut=$((t - $(cat "$CLOSED")))
	[ "$shut" -ge $((3 * 60 + GRACE)) ] || return 1
	rm -f "$CLOSED"
	power_off "$shut"
}

case "${1:-loop}" in
once)
	check || true
	;;
loop)
	while :; do
		check && exit 0
		sleep "$INTERVAL"
	done
	;;
*)
	echo "usage: lid.sh [once|loop]" >&2
	exit 2
	;;
esac
