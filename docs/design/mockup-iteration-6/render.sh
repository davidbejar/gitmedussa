#!/bin/zsh
# Renders every picture of this folder into png/ with a headless Google Chrome.
# 100 % = one pixel per point; 200 % = the device scale of a Retina Mac. The "zoom" pictures are
# the 100 % renders enlarged without smoothing (zoom.html), to judge what survives at 100 %.
set -e
DIR=${0:A:h}
CH="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
PROFILE=$(mktemp -d)
trap 'rm -rf "$PROFILE"' EXIT
shot() { # page, out, width, height, scale
  "$CH" --headless=new --disable-gpu --no-first-run --no-default-browser-check \
    --user-data-dir="$PROFILE" --hide-scrollbars --allow-file-access-from-files \
    --force-device-scale-factor=$5 --window-size=$3,$4 --virtual-time-budget=2000 \
    --screenshot="$DIR/png/$2" "file://$DIR/$1" >/dev/null 2>&1
  echo "png/$2"
}
both() { shot "$1" "$2-100.png" $3 $4 1; shot "$1" "$2-200.png" $3 $4 2; }
mkdir -p "$DIR/png"
both 1a-dividers-wide.html 1a-wide 1520 930
both "1b-dividers-compact.html?v=A" 1b-compact-A 1280 830
both "1b-dividers-compact.html?v=B" 1b-compact-B 1280 830
both 1c-dividers-history.html 1c-history 1520 930
both 1d-divider-states.html 1d-states 700 660
shot "2-stash-head-narrow.html?scale=1" 2-stash-head-100.png 980 640 1
shot "2-stash-head-narrow.html?scale=2" 2-stash-head-200.png 980 640 2
shot "2b-stash-head-turned.html?scale=1" 2b-stash-turned-100.png 1180 800 1
shot "2b-stash-head-turned.html?scale=2" 2b-stash-turned-200.png 1180 800 2
shot "2c-stash-tiny-snake.html?scale=1" 2c-stash-tiny-100.png 1340 720 1
shot "2c-stash-tiny-snake.html?scale=2" 2c-stash-tiny-200.png 1340 720 2
shot "2d-stash-full-graph.html?scale=1" 2d-stash-full-100.png 1880 860 1
shot "2d-stash-full-graph.html?scale=2" 2d-stash-full-200.png 1880 860 2
both 3a-hide-solo-icons.html 3a-icons 1000 680
both "3b-hide-solo-places.html?style=B" 3b-places 1440 1060
both "4-tooltips.html?v=A" 4-tooltips-A 1200 720
both "4-tooltips.html?v=B" 4-tooltips-B 1200 720
shot "zoom.html?src=png/1b-compact-A-100.png&z=3&title=Compact%20layout:%20the%20resting%20lines%20A%20and%20B,%20the%20100%25%20render%20enlarged%20300%25&crops=560,190,300,180,A%20full%20strength;560,190,300,180,B%20half%20strength,png/1b-compact-B-100.png" 1b-compact-A-B-100-zoom300.png 1900 700 1
shot "zoom.html?src=png/1d-states-100.png&z=4&title=Divider%20states,%20enlarged%20400%25%20from%20the%20100%25%20render&crops=150,100,140,120,Panel%20edge:%20rest;320,100,140,120,hover;490,100,140,120,drag;150,280,140,120,Column%20edge:%20rest;320,280,140,120,hover;490,280,140,120,drag;150,460,140,120,Blame%20gutter:%20rest;320,460,140,120,hover;490,460,140,120,drag" 1d-states-100-zoom400.png 1820 1720 1
shot "zoom.html?src=png/2-stash-head-100.png&z=6&title=Stash%20heads%20in%20the%20one-column%20graph,%20the%20100%25%20render%20enlarged%20600%25&crops=60,170,90,64,Reference:%20full%20graph;270,189,44,64,Today;410,189,44,64,A;550,189,44,64,B;690,189,44,64,C;830,189,44,64,D" 2-stash-head-100-zoom600.png 2100 560 1
shot "zoom.html?src=png/3a-icons-100.png&z=6&title=Hide%20and%20solo%20icons%20at%2014%20pt,%20the%20100%25%20render%20enlarged%20600%25&crops=700,96,100,84,A;700,286,100,84,B;700,476,100,84,C" 3a-icons-100-zoom600.png 1960 640 1
shot "zoom.html?src=png/2b-stash-turned-100.png&z=5&title=Turned%20D2%20heads%20in%20the%20one-column%20graph,%20the%20100%25%20render%20enlarged%20500%25&crops=24,205,60,68,Today;164,205,60,68,Upright%20D2;304,205,60,68,A%2090%20jaw%20down;444,205,60,68,B%2090;584,205,60,68,C%2045;724,205,60,68,D%2030;864,205,60,68,E%2060;1004,205,60,68,F%2045%20short%20tongue" 2b-stash-turned-100-zoom500.png 1800 880 1
shot "zoom.html?src=png/2c-stash-tiny-100.png&z=5&title=The%20stash%20as%20a%20tiny%20snake,%20the%20100%25%20render%20enlarged%20500%25&crops=24,212,50,64,Today;152,212,50,64,2b%20D;280,212,50,64,A;408,212,50,64,B;536,212,50,64,C;664,212,50,64,D;792,212,50,64,E;920,212,50,64,F;1048,212,50,64,G;1176,212,50,64,H" 2c-stash-tiny-100-zoom500.png 2900 480 1
