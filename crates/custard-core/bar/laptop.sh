# Finds what the bar's laptop modules work with:
#
#   sh laptop.sh backlight [root]   the screen's backlight, as one
#                                   tab-separated line, or nothing:
#                                   <device folder>  <name>  <how to set it>
#   sh laptop.sh profiles [root]    "yes" when a power profiles service is
#                                   installed (power-profiles-daemon or
#                                   tuned-ppd), else nothing
#   sh laptop.sh sunset             "yes" when hyprsunset is installed
#
# How to set the backlight is "brightnessctl" when that is installed, else
# "logind", which lets the user's own session set it with no extra program.
# [root] stands in for / in tests.

what=$1
root=${2:-}

case $what in
backlight)
    # A laptop can have more than one: the firmware's is the one meant to
    # be used, then the platform's, then a raw one.
    for type in firmware platform raw; do
        for d in "$root"/sys/class/backlight/*; do
            [ -r "$d/max_brightness" ] || continue
            [ "$(cat "$d/type" 2>/dev/null)" = "$type" ] || continue
            how=logind
            command -v brightnessctl >/dev/null 2>&1 && how=brightnessctl
            printf '%s\t%s\t%s\n' "$d" "${d##*/}" "$how"
            exit 0
        done
    done
    ;;
profiles)
    for dir in "$root"/usr/share/dbus-1/system-services "$root"/etc/dbus-1/system-services; do
        for name in net.hadess.PowerProfiles org.freedesktop.UPower.PowerProfiles; do
            if [ -e "$dir/$name.service" ]; then
                echo yes
                exit 0
            fi
        done
    done
    ;;
sunset)
    command -v hyprsunset >/dev/null 2>&1 && echo yes
    ;;
esac
exit 0
