#!/usr/bin/env python3
"""Builds the invented demo repository `aurora-station`, the same every time.

    make-demo-repo.py <new-folder> [--profile station|dashboard|gateway] [--commits N] [--quiet]

The repository is an imaginary weather-station product: C firmware, a Python gateway and a
JavaScript dashboard, with docs. Everything in it is made up: the authors, the e-mail addresses
(on the reserved `.example` domain), the sensors, the code and the dates. It exists so that the
documentation's pictures of gitMedussa show a believable repository that belongs to nobody.

What it contains (profile `station`, the default): about 640 commits by 8 invented authors over
five and a half years, about 18 local branches that run in parallel and merge into each other,
release tags, two remotes' worth of remote-tracking refs (made locally, no network), three
stashes, an uncommitted change in the work tree, and one long file that was renamed once.

The folder's name is what gitMedussa's status bar shows, so pass a path that ends in
`aurora-station`. The profiles `dashboard` and `gateway` make two small companion repositories
for the "several tabs" picture; pass a folder that ends in `aurora-dashboard` or `aurora-gateway`.

It is deterministic: the same arguments always give the same commit ids. Standard library only
(Python 3.9 or later), and the `git` on the PATH. The history is written with one
`git fast-import` stream; the stashes and the work tree change are made with real `git` commands
with fixed dates. No git configuration of the person who runs it is read (`GIT_CONFIG_GLOBAL`
and `GIT_CONFIG_NOSYSTEM` are set), and nothing leaves the machine.

On success it prints one JSON line with the head commit, the checked-out branch and the counts.
"""
import argparse
import calendar
import json
import os
import re
import subprocess
import sys
import datetime
import collections

# --------------------------------------------------------------------------------------------
# A small deterministic random number generator: the same on every Python version.
# --------------------------------------------------------------------------------------------


class Rng(object):
    def __init__(self, seed):
        self.state = (seed * 2654435761 + 12345) % (1 << 64)
        for _ in range(8):
            self.next()

    def next(self):
        # xorshift64*
        x = self.state
        x ^= x >> 12
        x ^= (x << 25) % (1 << 64)
        x ^= x >> 27
        self.state = x
        return (x * 2685821657736338717) % (1 << 64)

    def below(self, n):
        return (self.next() >> 11) % n

    def chance(self, p):
        return (self.next() >> 11) % 10000 < int(p * 10000)

    def pick(self, items):
        return items[self.below(len(items))]

    def weighted(self, pairs):
        total = sum(w for _, w in pairs)
        r = self.below(total)
        for item, w in pairs:
            if r < w:
                return item
            r -= w
        return pairs[-1][0]


# --------------------------------------------------------------------------------------------
# The invented team.  (name, e-mail, UTC offset in minutes, joined as a fraction of the timeline,
# left as a fraction, area weights)
# --------------------------------------------------------------------------------------------

DOMAIN = "aurora-station.example"
AUTHORS = [
    ("Elena Voss", "elena.voss", 60, 0.00, 1.00, {"firmware": 6, "gateway": 2, "dashboard": 0, "docs": 2}),
    ("Tomas Ribeiro", "tomas.ribeiro", 0, 0.00, 0.62, {"firmware": 7, "gateway": 1, "dashboard": 0, "docs": 1}),
    ("Priya Raman", "priya.raman", 330, 0.00, 1.00, {"firmware": 0, "gateway": 8, "dashboard": 1, "docs": 2}),
    ("Jonas Albrecht", "jonas.albrecht", 60, 0.14, 1.00, {"firmware": 1, "gateway": 6, "dashboard": 1, "docs": 1}),
    ("Mei-Lin Zhao", "meilin.zhao", 480, 0.14, 1.00, {"firmware": 0, "gateway": 1, "dashboard": 8, "docs": 1}),
    ("Dario Castellan", "dario.castellan", 120, 0.32, 1.00, {"firmware": 6, "gateway": 1, "dashboard": 0, "docs": 1}),
    ("Sofia Marchetti", "sofia.marchetti", 60, 0.40, 1.00, {"firmware": 0, "gateway": 1, "dashboard": 5, "docs": 6}),
    ("Kwame Asante", "kwame.asante", 0, 0.62, 1.00, {"firmware": 3, "gateway": 5, "dashboard": 1, "docs": 1}),
]

START = datetime.datetime(2021, 3, 8, 8, 0, 0)  # UTC; the first commit
END = datetime.datetime(2026, 12, 10, 18, 0, 0)  # UTC; the last: nothing is in the future

NOUNS = [
    "temperature", "humidity", "pressure", "wind_speed", "wind_gust", "wind_dir", "rain_rate",
    "battery_mv", "solar_mv", "uv_index", "lux", "soil_moisture", "dew_point", "pm25",
    "lightning_dist", "cloud_base",
]
UNITS = {
    "temperature": "deg C", "humidity": "%", "pressure": "hPa", "wind_speed": "m/s", "wind_gust": "m/s",
    "wind_dir": "deg", "rain_rate": "mm/h", "battery_mv": "mV", "solar_mv": "mV", "uv_index": "",
    "lux": "lx", "soil_moisture": "%", "dew_point": "deg C", "pm25": "ug/m3", "lightning_dist": "km",
    "cloud_base": "m",
}


def words(noun):
    return noun.replace("_", " ")


def upper(noun):
    return noun.upper()


def camel(noun):
    return "".join(part.capitalize() for part in noun.split("_"))


def lower_camel(noun):
    c = camel(noun)
    return c[0].lower() + c[1:]


# --------------------------------------------------------------------------------------------
# Code blocks.  A file is a list of blocks (lists of lines, no blank lines inside) joined by one
# blank line.  Each generator returns (name, lines).
# --------------------------------------------------------------------------------------------


def c_read(r, n):
    return "read_" + n, [
        "static int read_%s(struct sample *out)" % n,
        "{",
        "    int raw = i2c_read_word(0x%02x, REG_%s);" % (0x40 + r.below(0x30), upper(n)),
        "    if (raw < 0) {",
        '        log_warn("%s: read failed (%%d)", raw);' % n,
        "        return raw;",
        "    }",
        "    out->%s = (raw * %d) / 1000;" % (n, 250 + r.below(1500)),
        "    return 0;",
        "}",
    ]


def c_filter(r, n):
    w = 4 + 4 * r.below(4)
    return "filter_" + n, [
        "static int filter_%s(int value)" % n,
        "{",
        "    static int window[%d];" % w,
        "    static int head;",
        "    int sum = 0;",
        "    window[head] = value;",
        "    head = (head + 1) %% %d;" % w,
        "    for (int i = 0; i < %d; i++)" % w,
        "        sum += window[i];",
        "    return sum / %d;" % w,
        "}",
    ]


def c_range(r, n):
    lo = -400 + r.below(400)
    return n + "_in_range", [
        "static bool %s_in_range(int value)" % n,
        "{",
        "    return value >= %d && value <= %d;" % (lo, lo + 800 + r.below(4000)),
        "}",
    ]


def c_irq(r, n):
    return n + "_irq_handler", [
        "static uint32_t last_%s_tick;" % n,
        "static volatile uint32_t %s_count;" % n,
        "void %s_irq_handler(void)" % n,
        "{",
        "    uint32_t now = ticks_ms();",
        "    if (now - last_%s_tick < %d) {" % (n, 5 + r.below(40)),
        "        return;",
        "    }",
        "    last_%s_tick = now;" % n,
        "    %s_count++;" % n,
        "}",
    ]


def c_encode(r, n):
    return "encode_" + n, [
        "static size_t encode_%s(uint8_t *buf, int value)" % n,
        "{",
        "    buf[0] = TAG_%s;" % upper(n),
        "    buf[1] = (uint8_t)(value >> 8);",
        "    buf[2] = (uint8_t)(value & 0xff);",
        "    return 3;",
        "}",
    ]


def c_calibrate(r, n):
    return "calibrate_" + n, [
        "static int calibrate_%s(int raw)" % n,
        "{",
        "    int offset = %d;" % (r.below(60) - 30),
        "    return (raw - offset) * %d / %d;" % (900 + r.below(200), 1000),
        "}",
    ]


def c_sleep(r, n):
    return "sleep_until_%s_ready" % n, [
        "static void sleep_until_%s_ready(void)" % n,
        "{",
        "    while (!%s_ready()) {" % n,
        "        power_enter_light_sleep(%d);" % (5 + r.below(95)),
        "    }",
        "}",
    ]


def c_consts(r, n):
    return upper(n) + "_TIMEOUT_MS", [
        "#define %s_TIMEOUT_MS %d" % (upper(n), 50 * (1 + r.below(40))),
        "#define %s_RETRIES %d" % (upper(n), 1 + r.below(6)),
        "#define %s_SETTLE_MS %d" % (upper(n), 5 * (1 + r.below(30))),
    ]


C_TEMPLATES = [c_read, c_filter, c_range, c_irq, c_encode, c_calibrate, c_sleep, c_consts]


def p_decode(r, n):
    return "decode_" + n, [
        "def decode_%s(payload: bytes) -> float:" % n,
        '    raw = int.from_bytes(payload[:2], "big", signed=True)',
        "    return raw / %d" % (10 ** (1 + r.below(3))),
    ]


def p_plausible(r, n):
    lo = -50 + r.below(60)
    return n + "_is_plausible", [
        "def %s_is_plausible(value: float) -> bool:" % n,
        "    return %d <= value <= %d" % (lo, lo + 100 + r.below(900)),
    ]


def p_store(r, n):
    return "store_" + n, [
        "def store_%s(db, station_id: str, ts: int, value: float) -> None:" % n,
        "    db.execute(",
        '        "INSERT INTO readings (station, ts, kind, value) VALUES (?, ?, \'%s\', ?)",' % n,
        "        (station_id, ts, value),",
        "    )",
    ]


def p_route(r, n):
    return "get_" + n, [
        '@app.route("/api/v1/%s")' % n,
        "def get_%s():" % n,
        '    since = int(request.args.get("since", 0))',
        '    return jsonify(fetch_series("%s", since, limit=%d))' % (n, 100 * (1 + r.below(20))),
    ]


def p_offset(r, n):
    return "apply_%s_offset" % n, [
        "def apply_%s_offset(value: float, station: Station) -> float:" % n,
        '    return value + station.offsets.get("%s", %d.0)' % (n, r.below(7) - 3),
    ]


def p_consts(r, n):
    return upper(n) + "_MAX_AGE_S", [
        "%s_MAX_AGE_S = %d" % (upper(n), 60 * (1 + r.below(120))),
        "%s_BATCH = %d" % (upper(n), 10 * (1 + r.below(30))),
    ]


PY_TEMPLATES = [p_decode, p_plausible, p_store, p_route, p_offset, p_consts]


def j_format(r, n):
    return "format" + camel(n), [
        "export function format%s(value) {" % camel(n),
        "  return `${value.toFixed(%d)} %s`;" % (r.below(3), UNITS[n]),
        "}",
    ]


def j_fetch(r, n):
    return "fetch" + camel(n), [
        "export async function fetch%s(since) {" % camel(n),
        "  const res = await fetch(`/api/v1/%s?since=${since}`);" % n,
        "  if (!res.ok) {",
        '    throw new Error("%s request failed: " + res.status);' % n,
        "  }",
        "  return res.json();",
        "}",
    ]


def j_series(r, n):
    return lower_camel(n) + "Series", [
        "export function %sSeries(points) {" % lower_camel(n),
        "  return points.map((p) => ({ x: p.ts * 1000, y: p.value }));",
        "}",
    ]


def j_card(r, n):
    return "render" + camel(n) + "Card", [
        "function render%sCard(el, latest) {" % camel(n),
        '  el.querySelector(".value").textContent = format%s(latest.value);' % camel(n),
        '  el.classList.toggle("stale", Date.now() - latest.ts * 1000 > %d);' % (60000 * (1 + r.below(30))),
        "}",
    ]


def j_consts(r, n):
    return upper(n) + "_REFRESH_MS", [
        "const %s_REFRESH_MS = %d;" % (upper(n), 1000 * (1 + r.below(60))),
        "const %s_POINTS = %d;" % (upper(n), 50 * (1 + r.below(20))),
    ]


JS_TEMPLATES = [j_format, j_fetch, j_series, j_card, j_consts]


def css_card(r, n):
    return ".card-" + n.replace("_", "-"), [
        ".card-%s {" % n.replace("_", "-"),
        "  grid-column: span %d;" % (1 + r.below(2)),
        "  padding: %dpx;" % (8 + 4 * r.below(4)),
        "}",
    ]


def md_section(r, n):
    return "## " + words(n).capitalize() + " readings", [
        "## %s readings" % words(n).capitalize(),
        "",
        "Stations report %s every %d seconds. The gateway rejects values outside the range in"
        % (words(n), 10 * (1 + r.below(30))),
        "`gateway/aurora_gateway/config.py` and keeps the last %d readings of each station in memory."
        % (50 * (1 + r.below(10))),
    ]


# --------------------------------------------------------------------------------------------
# The files.  path -> (language, templates, nouns it may be about, header lines, weight in area)
# --------------------------------------------------------------------------------------------

LONG_OLD = "firmware/src/sampler.c"
LONG_NEW = "firmware/src/sampling.c"

C_HEAD = ["#include <stdint.h>", "#include <stdbool.h>", '#include "config.h"', '#include "sample.h"']

FILES = {
    LONG_OLD: ("c", C_TEMPLATES, NOUNS[:12], C_HEAD + ['#include "i2c.h"', '#include "log.h"'], "firmware", 9),
    "firmware/src/main.c": ("c", [c_sleep, c_consts, c_irq], NOUNS[:6], C_HEAD, "firmware", 1),
    "firmware/src/sensors/bme280.c": ("c", [c_read, c_calibrate, c_range, c_consts], NOUNS[:4], C_HEAD, "firmware", 2),
    "firmware/src/sensors/anemometer.c": ("c", [c_irq, c_filter, c_encode], NOUNS[3:6], C_HEAD, "firmware", 2),
    "firmware/src/sensors/rain_gauge.c": ("c", [c_irq, c_range, c_consts], ["rain_rate", "soil_moisture"], C_HEAD, "firmware", 1),
    "firmware/src/power.c": ("c", [c_sleep, c_consts, c_range], ["battery_mv", "solar_mv"], C_HEAD, "firmware", 2),
    "firmware/src/radio.c": ("c", [c_encode, c_consts, c_range], NOUNS[:12], C_HEAD, "firmware", 3),
    "firmware/src/storage.c": ("c", [c_encode, c_range, c_consts], NOUNS[:8], C_HEAD, "firmware", 1),
    "gateway/aurora_gateway/decode.py": ("py", [p_decode, p_plausible, p_consts], NOUNS, ["import struct", "", "from .config import SCALES"], "gateway", 5),
    "gateway/aurora_gateway/ingest.py": ("py", [p_plausible, p_consts, p_offset], NOUNS, ["import logging", "import time", "", "from .decode import decode_frame"], "gateway", 4),
    "gateway/aurora_gateway/store.py": ("py", [p_store, p_consts], NOUNS, ["import sqlite3", "", "SCHEMA_VERSION = 4"], "gateway", 3),
    "gateway/aurora_gateway/api.py": ("py", [p_route, p_consts], NOUNS, ["from flask import Flask, jsonify, request", "", "app = Flask(__name__)"], "gateway", 4),
    "gateway/aurora_gateway/calibrate.py": ("py", [p_offset, p_plausible], NOUNS, ["from dataclasses import dataclass, field"], "gateway", 2),
    "gateway/tests/test_decode.py": ("py", [p_plausible], NOUNS[:6], ["import unittest", "", "from aurora_gateway import decode"], "gateway", 1),
    "dashboard/src/app.js": ("js", [j_card, j_consts], NOUNS, ['import { fetchTemperature } from "./api.js";'], "dashboard", 4),
    "dashboard/src/api.js": ("js", [j_fetch], NOUNS, ['const BASE = "/api/v1";'], "dashboard", 3),
    "dashboard/src/chart.js": ("js", [j_series, j_consts], NOUNS, ['import { scaleLinear } from "./scale.js";'], "dashboard", 4),
    "dashboard/src/units.js": ("js", [j_format], NOUNS, ["// Formats readings for the cards and the chart axes."], "dashboard", 2),
    "dashboard/src/theme.css": ("css", [css_card], NOUNS, [":root {", "  --accent: #3aa8a0;", "}"], "dashboard", 2),
    "docs/protocol.md": ("md", [md_section], NOUNS, ["# Station protocol", "", "The frames a station sends to the gateway."], "docs", 4),
    "docs/calibration.md": ("md", [md_section], NOUNS[:8], ["# Calibration", "", "How a station's sensors are checked against a reference."], "docs", 2),
}

FILES[LONG_NEW] = FILES[LONG_OLD]

SCAFFOLD_EXTRA = {
    "README.md": "# Aurora Station\n\nOpen firmware and software for a small solar weather station: a sensor board that sleeps\nmost of the time, a gateway that collects its radio frames, and a dashboard.\n\n- `firmware/` runs on the station (C).\n- `gateway/` receives, checks and stores the readings (Python).\n- `dashboard/` shows them (JavaScript).\n- `docs/` describes the protocol and the calibration.\n",
    "LICENSE": "MIT License\n\nCopyright (c) 2021 The Aurora Station contributors\n\nPermission is hereby granted, free of charge, to any person obtaining a copy of this software\nand associated documentation files (the \"Software\"), to deal in the Software without\nrestriction.\n",
    ".gitignore": "build/\n__pycache__/\nnode_modules/\n*.sqlite\n.venv/\n",
    "firmware/Makefile": "CC ?= arm-none-eabi-gcc\nCFLAGS = -Os -Wall -Wextra -Iinclude\nSRC = $(wildcard src/*.c src/sensors/*.c)\n\nall: build/aurora.elf\n\nbuild/aurora.elf: $(SRC)\n\t$(CC) $(CFLAGS) -o $@ $^\n",
    "firmware/include/version.h": '#define AURORA_VERSION "0.0.0"\n',
    "firmware/include/config.h": "#define SAMPLE_INTERVAL_MS 60000\n#define RADIO_CHANNEL 7\n#define MAX_PAYLOAD 48\n",
    "gateway/pyproject.toml": '[project]\nname = "aurora-gateway"\nversion = "0.0.0"\nrequires-python = ">=3.9"\ndependencies = ["flask"]\n',
    "dashboard/package.json": '{\n  "name": "aurora-dashboard",\n  "version": "0.0.0",\n  "type": "module"\n}\n',
    "dashboard/index.html": '<!doctype html>\n<html lang="en">\n<head>\n  <meta charset="utf-8">\n  <title>Aurora Station</title>\n  <link rel="stylesheet" href="src/theme.css">\n</head>\n<body>\n  <main id="cards"></main>\n  <script type="module" src="src/app.js"></script>\n</body>\n</html>\n',
    "CHANGELOG.md": "# Changelog\n",
}

PROFILES = {
    "station": ("firmware", "gateway", "dashboard", "docs"),
    "dashboard": ("dashboard", "docs"),
    "gateway": ("gateway", "docs"),
}

# --------------------------------------------------------------------------------------------
# Words for branch names and messages.
# --------------------------------------------------------------------------------------------

BRANCH_THINGS = {
    "firmware": ["lora-retry-backoff", "ota-updates", "low-battery-mode", "anemometer-debounce",
                 "rain-gauge-overflow", "i2c-bus-recovery", "watchdog-reset-reason", "flash-wear-leveling",
                 "sleep-current", "gust-detection", "solar-charge-curve", "bme280-oversampling",
                 "radio-duty-cycle", "uv-sensor-support", "boot-self-test", "clock-drift"],
    "gateway": ["batch-inserts", "frame-checksum", "duplicate-frames", "station-offsets", "retention-policy",
                "api-pagination", "ingest-queue", "sqlite-wal", "rate-limits", "time-sync", "csv-export",
                "calibration-import", "health-endpoint", "backfill-tool"],
    "dashboard": ["dark-mode", "chart-zoom", "station-picker", "stale-badges", "units-switch", "wind-rose",
                  "rain-totals", "mobile-layout", "keyboard-shortcuts", "forecast-card", "print-view",
                  "empty-states"],
    "docs": ["protocol-v3", "calibration-guide", "wiring-diagrams", "faq", "release-process"],
}
KEEPERS = [
    ("feature/solar-forecast", "dashboard"), ("feature/lora-mesh", "firmware"),
    ("feature/ota-updates", "firmware"), ("fix/rain-gauge-overflow", "firmware"),
    ("feature/export-csv", "gateway"), ("feature/dark-mode", "dashboard"),
    ("chore/ci-cache", "gateway"), ("docs/protocol-v3", "docs"),
    ("experiment/ble-provisioning", "firmware"), ("fix/stale-badge-timezone", "dashboard"),
]
KEEPER_NAMES = set(k for k, _ in KEEPERS)

REASONS = {
    "firmware": [
        "The previous value was too tight for sensors that warm up slowly.",
        "Measured on the bench rig with the battery at 3.3 V.",
        "A station in the field reset twice a day because of this.",
        "This keeps the radio's duty cycle inside the legal limit.",
        "The old code overflowed after about 49 days of uptime.",
    ],
    "gateway": [
        "A busy gateway saw this about once an hour.",
        "The change is covered by a test with a frame captured from a real station.",
        "Frames are checked before they are stored, so bad readings never reach the database.",
        "Existing databases are migrated on start.",
    ],
    "dashboard": [
        "Checked in the three browsers we support.",
        "The chart redraws once per animation frame instead of once per reading.",
        "Long station names no longer push the cards out of the grid.",
    ],
    "docs": [
        "Written after the installation day with the first three users.",
        "The numbers match the current firmware.",
    ],
}

TAG_TIMES = [0.10, 0.19, 0.27, 0.36, 0.43, 0.50, 0.57, 0.64, 0.70, 0.76, 0.82, 0.87, 0.92, 0.96]
TAG_NAMES = ["v0.1.0", "v0.2.0", "v0.3.0", "v0.4.0", "v1.0.0", "v1.1.0", "v1.2.0", "v1.3.0", "v1.4.0",
             "v2.0.0", "v2.1.0", "v2.2.0", "v2.3.0", "v2.4.0"]
RELEASE_BRANCH_AT = {"v1.0.0": "release/1.0", "v1.3.0": "release/1.3", "v2.0.0": "release/2.0", "v2.3.0": "release/2.3"}


# --------------------------------------------------------------------------------------------
# What a good team writes.  Subjects are plain sentences built from these phrases; none is cut,
# and the builder keeps each one under 70 characters and uses no subject more than twice.
# --------------------------------------------------------------------------------------------

NOUN_PHRASE = {
    "temperature": "temperature", "humidity": "humidity", "pressure": "air pressure", "wind_speed": "wind speed",
    "wind_gust": "wind gust", "wind_dir": "wind direction", "rain_rate": "rain rate", "battery_mv": "battery voltage",
    "solar_mv": "solar panel voltage", "uv_index": "UV index", "lux": "light level", "soil_moisture": "soil moisture",
    "dew_point": "dew point", "pm25": "PM2.5", "lightning_dist": "lightning distance", "cloud_base": "cloud base height",
}
SCOPE_STEMS = ("sampling", "sampler", "radio", "power", "storage", "bme280", "anemometer", "rain_gauge", "decode",
               "ingest", "store", "api", "chart", "units", "app", "theme")
AREA_PREFIX = {"firmware": "firmware", "gateway": "gateway", "dashboard": "dashboard", "docs": "docs"}

ADD = {
    "c_read": ["Read {np} from the sensor", "Add a {np} reader", "Read {np} over I2C", "Support the {np} sensor"],
    "c_filter": ["Smooth {np} readings with a moving average", "Filter noise out of {np}", "Average the last few {np} samples"],
    "c_range": ["Reject implausible {np} values", "Check {np} against its valid range", "Add a range check for {np}"],
    "c_irq": ["Count {np} pulses in an interrupt handler", "Debounce the {np} interrupt", "Count {np} events without polling"],
    "c_encode": ["Send {np} in the radio frame", "Encode {np} for the radio", "Add a {np} field to the frame format"],
    "c_calibrate": ["Calibrate {np} against the reference", "Apply a stored offset to {np}", "Correct {np} drift on the station"],
    "c_sleep": ["Sleep until {np} is ready", "Wait for {np} without busy-looping", "Save power while waiting for {np}"],
    "c_consts": ["Make the {np} timing configurable", "Add a timeout and retries for {np}", "Read the {np} limits from config.h"],
    "p_decode": ["Decode {np} frames", "Decode {np} from the station payload", "Add a decoder for {np}"],
    "p_plausible": ["Reject implausible {np} readings", "Check that {np} is plausible before storing", "Add a plausibility check for {np}"],
    "p_store": ["Store {np} readings", "Save {np} in the readings table", "Write {np} to the database"],
    "p_route": ["Serve {np} over the API", "Add the {np} endpoint", "Expose {np} history in the API"],
    "p_offset": ["Apply per-station offsets to {np}", "Add a station offset for {np}", "Correct {np} per station"],
    "p_consts": ["Cap how much {np} history is kept", "Configure how long {np} is kept", "Batch {np} writes"],
    "j_format": ["Format {np} with its unit", "Show the unit next to {np}", "Round {np} for display"],
    "j_fetch": ["Fetch {np} from the API", "Load {np} history on start", "Add a client call for {np}"],
    "j_series": ["Chart {np} over time", "Plot {np} on the main chart", "Add a {np} series to the chart"],
    "j_card": ["Add a {np} card", "Show {np} on the overview", "Mark stale {np} cards"],
    "j_consts": ["Add a refresh interval for {np}", "Limit the {np} chart to fewer points", "Make the {np} refresh rate a setting"],
    "css_card": ["Lay out the {np} card in the grid", "Tidy the {np} card spacing", "Give the {np} card its own style"],
    "md_section": ["Document {np} readings", "Describe {np} in the protocol", "Explain how {np} is checked", "Write up {np}"],
}
ADD_FIX = {
    "c_read": ["Handle a failed {np} read", "Stop a failed {np} read from stalling the loop", "Return an error when the {np} sensor is silent"],
    "c_filter": ["Fix the {np} filter drifting at start-up", "Reset the {np} filter after a sensor error"],
    "c_range": ["Discard out-of-range {np} readings", "Stop reporting {np} spikes"],
    "c_irq": ["Fix a double count in the {np} interrupt", "Ignore {np} glitches shorter than the debounce time"],
    "c_encode": ["Fix the sign of {np} in the radio frame", "Fix {np} byte order in the frame"],
    "c_calibrate": ["Fix the {np} offset after calibration", "Correct the {np} scale factor"],
    "c_sleep": ["Fix a hang while waiting for {np}", "Wake for {np} after a missed interrupt"],
    "c_consts": ["Give {np} more time to settle", "Retry {np} before reporting a fault"],
    "p_decode": ["Fix the sign of {np} when decoding", "Fix {np} scaling in the decoder"],
    "p_plausible": ["Stop dropping valid {np} readings", "Widen the {np} limits for cold sites"],
    "p_store": ["Fix duplicate {np} rows", "Fix {np} not being stored after a restart"],
    "p_route": ["Make the {np} endpoint honour since", "Return an empty list for {np} instead of an error"],
    "p_offset": ["Fix the {np} offset being applied twice", "Apply the {np} offset before the range check"],
    "p_consts": ["Keep {np} in memory for longer", "Raise the {np} batch limit that stalled ingest"],
    "j_format": ["Fix the {np} unit label", "Fix {np} rounding on the cards"],
    "j_fetch": ["Show an error when the {np} request fails", "Retry the {np} request once"],
    "j_series": ["Fix the {np} series starting at zero", "Fix {np} points drawn out of order"],
    "j_card": ["Fix the {np} card showing old values", "Fix the stale mark on the {np} card"],
    "j_consts": ["Fix the {np} chart refreshing too often", "Stop the {np} chart from freezing on long ranges"],
    "css_card": ["Fix the {np} card overflowing on phones", "Fix the {np} card clipped in print"],
    "md_section": ["Correct the {np} section", "Fix the {np} numbers in the protocol"],
}
IMPROVE = {
    "c_read": ["Retry a failed {np} read before giving up", "Retry {np} reads three times", "Retry a {np} read that hits a busy bus"],
    "c_filter": ["Average only the {np} samples we have", "Ignore empty slots in the {np} average"],
    "p_store": ["Ignore repeated {np} frames when storing", "Store each {np} reading in one transaction"],
    "j_fetch": ["Allow cancelling the {np} request", "Return an empty list when there is no {np} data", "Show the server's message when {np} fails"],
}
IMPROVE_FIX = {
    "c_read": ["Fix {np} read failures on a busy bus", "Retry the {np} read when the bus is busy"],
    "c_filter": ["Fix the {np} average right after boot", "Fix {np} reading too low after a reset"],
    "p_store": ["Fix duplicate {np} rows after a retransmit", "Fix {np} rows lost on a crash"],
    "j_fetch": ["Fix {np} request errors hiding the cause", "Fix the {np} request failing on an empty answer"],
}
ROLES = [
    ("sleep_until_", "sleep helper"), ("_irq_handler", "interrupt handler"), ("_in_range", "range check"),
    ("_is_plausible", "plausibility check"), ("read_", "reader"), ("filter_", "filter"), ("encode_", "encoder"),
    ("decode_", "decoder"), ("calibrate_", "calibration"), ("store_", "storage code"), ("get_", "endpoint"),
    ("apply_", "offset code"), ("format", "formatter"), ("fetch", "request code"), ("render", "card"),
    ("Series", "chart series"), (".card-", "card style"),
]


def noun_of(name):
    """The sensor a function, constant or heading is about, or None."""
    norm = re.sub(r"[^a-z0-9]", "", name.lower())
    for n in sorted(NOUNS, key=len, reverse=True):
        if n.replace("_", "") in norm:
            return n
    return None


def role_of(name):
    for key, role in ROLES:
        if key in name:
            return role
    return ""


def humanise_constant(name):
    tokens = [t for t in name.lower().split("_") if t]
    while len(tokens) > 1 and tokens[-1] in ("ms", "s", "mv"):
        tokens.pop()
    text = " ".join(tokens)
    for old, new in (("points", "chart point limit"), ("batch", "write batch size"), ("max age", "maximum age"),
                     ("refresh", "refresh interval"), ("settle", "settle time")):
        if text.endswith(old):
            text = text[: -len(old)] + new
    for n in NOUNS:
        text = text.replace(words(n), NOUN_PHRASE[n])
    return text


def decap(text):
    if len(text) > 1 and text[0].isupper() and text[1].islower():
        return text[0].lower() + text[1:]
    return text



# --------------------------------------------------------------------------------------------
# The builder.
# --------------------------------------------------------------------------------------------


class Branch(object):
    def __init__(self, name, parent, state, tip, owner, area, kind, planned, files):
        self.name = name
        self.parent = parent  # Branch or None
        self.state = state  # dict path -> text
        self.base_state = dict(state)
        self.tip = tip  # mark
        self.owner = owner
        self.area = area
        self.kind = kind  # main, feature, keeper, release
        self.planned = planned
        self.made = 0
        self.files = files  # the files this branch likes to touch
        self.marks = [tip]  # every commit mark made on it, oldest first
        self.live = True
        self.keep_ref = False
        self.pre_rename = False


class Builder(object):
    def __init__(self, profile, total):
        self.profile = profile
        self.areas = PROFILES[profile]
        self.total = total
        self.r = Rng(2021 + len(profile))
        self.out = []  # stream chunks (bytes)
        self.next_mark = 1
        self.step = 0
        self.last_epoch = 0
        self.pr_number = 100
        self.commits = 0
        self.tags = []  # (name, mark, annotated, author idx, message)
        self.rename_done = False
        self.long_path = LONG_OLD
        self.branches = []
        self.kept = []
        self.log = []
        self.subjects = collections.Counter()  # first lines used so far
        self.issue_number = 410
        self.sweeps = 0

    # ---- time and people ----

    def when(self):
        """The time of the commit made at the current step, as (epoch, tz minutes of the author)."""
        x = float(self.step) / float(self.total)
        shaped = x ** 1.3
        span = (END - START).total_seconds()
        base = shaped * span
        # Work hours of the author's local day: 8 to 18, set by the generator.
        day = int(base // 86400)
        hour = 9 * 3600 + self.r.below(9 * 3600)
        epoch = int(calendar.timegm(START.timetuple())) // 86400 * 86400 + day * 86400 + hour
        epoch = max(epoch, self.last_epoch + 90 + self.r.below(3600))
        epoch = min(epoch, int(calendar.timegm(END.timetuple())))
        self.last_epoch = epoch
        return epoch

    def author_of(self, area, preferred=None):
        x = float(self.step) / float(self.total)
        if preferred is not None and self.r.chance(0.8):
            a = AUTHORS[preferred]
            if a[3] <= x <= a[4]:
                return preferred
        pairs = []
        for i, a in enumerate(AUTHORS):
            if a[3] <= x <= a[4]:
                w = a[5].get(area, 0)
                if w:
                    pairs.append((i, w))
        if not pairs:
            pairs = [(0, 1)]
        return self.r.weighted(pairs)

    def person(self, idx, epoch):
        name, local, tz, _, _, _ = AUTHORS[idx]
        sign = "+" if tz >= 0 else "-"
        return "%s <%s@%s> %d %s%02d%02d" % (name, local, DOMAIN, epoch, sign, abs(tz) // 60, abs(tz) % 60)

    # ---- the stream ----

    def emit(self, text):
        self.out.append(text.encode("utf-8") if isinstance(text, str) else text)

    def data(self, text):
        raw = text.encode("utf-8")
        self.emit("data %d\n" % len(raw))
        self.emit(raw)
        self.emit("\n")

    def commit(self, branch, idx, message, changes, deletes=(), renames=(), merge_with=None, epoch=None):
        """Writes one commit on `branch` (state is updated by the caller first). Returns its mark."""
        if epoch is None:
            epoch = self.when()
        first, sep, rest = message.partition("\n")
        if self.subjects[first] >= 2:
            first = self.unique(first)
            message = first + sep + rest
        self.subjects[first] += 1
        mark = self.next_mark
        self.next_mark += 1
        who = self.person(idx, epoch)
        self.emit("commit refs/heads/_import\nmark :%d\nauthor %s\ncommitter %s\n" % (mark, who, who))
        self.data(message)
        if branch.tip is not None:
            self.emit("from :%d\n" % branch.tip)
        if merge_with is not None:
            self.emit("merge :%d\n" % merge_with)
        for old, new in renames:
            self.emit("R %s %s\n" % (old, new))
        for path in deletes:
            self.emit("D %s\n" % path)
        for path in sorted(changes):
            self.emit("M 100644 inline %s\n" % path)
            self.data(changes[path])
        branch.tip = mark
        branch.marks.append(mark)
        self.commits += 1
        return mark

    # ---- file content ----

    def new_file(self, path):
        lang, templates, nouns, head, area, _ = FILES[path]
        lines = []
        blocks = []
        if lang == "c":
            blocks.append(head)
            pass
        elif lang == "md":
            blocks.append(head)
        else:
            blocks.append(head)
        text = "\n\n".join("\n".join(b) for b in blocks) + "\n"
        branch_dummy = None
        return text

    def blocks(self, text):
        return [b for b in text.rstrip("\n").split("\n\n")]

    def join(self, blocks):
        return "\n\n".join(blocks) + "\n"

    def op_add(self, path, text, wanted_noun=None):
        lang, templates, nouns, _, _, _ = FILES[path]
        for _ in range(8):
            tpl = self.r.pick(templates)
            noun = wanted_noun if wanted_noun in nouns else self.r.pick(nouns)
            name, lines = tpl(self.r, noun)
            key = name
            if key not in text:
                blocks = self.blocks(text)
                at = 1 + self.r.below(len(blocks)) if len(blocks) > 1 else 1
                if lang == "c" and at > len(blocks):
                    at = len(blocks)
                blocks.insert(at, "\n".join(lines))
                return self.join(blocks), ("add", name, (noun, tpl.__name__))
        return None

    def op_improve(self, path, text):
        """Rewrites one early version of a function into a better one: a real hunk of added and removed code."""
        blocks = self.blocks(text)
        cands = []
        for i, b in enumerate(blocks):
            lines = b.split("\n")
            first = lines[0]
            if re.match(r"static int read_\w+\(struct sample \*out\)$", first) and any(l.startswith("    int raw = i2c_read_word(") for l in lines):
                cands.append((i, "c_read"))
            elif re.match(r"static int filter_\w+\(int value\)$", first) and "    int sum = 0;" in lines and not any("filled" in l for l in lines):
                cands.append((i, "c_filter"))
            elif first.startswith("def store_") and len(lines) > 1 and lines[1] == "    db.execute(":
                cands.append((i, "p_store"))
            elif re.match(r"export async function fetch\w+\(since\) \{$", first):
                cands.append((i, "j_fetch"))
        if not cands:
            return None
        i, tpl = self.r.pick(cands)
        lines = blocks[i].split("\n")
        name = re.search(r"(?:function |def |int )(\w+)\(", lines[0]).group(1)
        noun = noun_of(name)
        if noun is None:
            return None
        if tpl == "c_read":
            out = []
            for l in lines:
                m = re.match(r"    int raw = (i2c_read_word\(.*\));$", l)
                if m:
                    out += ["    int raw = -1;", "    for (int attempt = 0; attempt < 3; attempt++) {", "        raw = %s;" % m.group(1),
                            "        if (raw >= 0) {", "            break;", "        }", "        delay_ms(5);", "    }"]
                elif "read failed (%d)" in l:
                    out.append(l.replace("read failed (%d)", "read failed after 3 tries (%d)"))
                elif l.startswith("    out->"):
                    out.append(re.sub(r"\(raw \* (\d+)\) / 1000", lambda m: "(raw * %s + 500) / 1000" % m.group(1), l))
                else:
                    out.append(l)
        elif tpl == "c_filter":
            w = re.search(r"window\[(\d+)\]", blocks[i]).group(1)
            out = []
            for l in lines:
                if l == "    static int head;":
                    out += [l, "    static int filled;"]
                elif l.startswith("    for (int i = 0; i < "):
                    out += ["    if (filled < %s) {" % w, "        filled++;", "    }", "    for (int i = 0; i < filled; i++) {"]
                elif l == "        sum += window[i];":
                    out += [l, "    }"]
                elif l.startswith("    return sum / "):
                    out.append("    return sum / filled;")
                else:
                    out.append(l)
        elif tpl == "p_store":
            out = [lines[0], '    """Stores one %s reading; a frame that arrives twice is ignored."""' % words(noun), "    with db:"]
            for l in lines[1:]:
                out.append(("    " + l) if l else l)
            out = [l.replace("INSERT INTO", "INSERT OR IGNORE INTO") for l in out]
        else:
            out = []
            for l in lines:
                if l.startswith("export async function fetch"):
                    out.append(l.replace("(since)", "(since, signal)"))
                elif "await fetch(" in l:
                    out.append(l.replace("}`);", "}`, { signal });"))
                elif l == "  if (!res.ok) {":
                    out += ["  if (res.status === 204) {", "    return [];", "  }", l, "    const detail = await res.text();"]
                elif "request failed:" in l:
                    out.append("    throw new Error(`%s request failed: ${res.status} ${detail}`);" % noun)
                else:
                    out.append(l)
        blocks[i] = "\n".join(out)
        return self.join(blocks), ("improve", name, (noun, tpl))

    def op_tweak(self, path, text):
        pat = re.compile(r"^(#define\s+(\w+)\s+|(\w+)\s*=\s*|const\s+(\w+)\s*=\s*)(-?\d+)(.*)$")
        lines = text.split("\n")
        spots = []
        for i, line in enumerate(lines):
            m = pat.match(line)
            if m:
                spots.append((i, m))
        if not spots:
            return None
        i, m = self.r.pick(spots)
        name = m.group(2) or m.group(3) or m.group(4)
        old = int(m.group(5))
        choices = [old * 2, max(1, old // 2), old + 1 + self.r.below(max(2, abs(old) // 4 + 1)), max(0, old - 1 - self.r.below(max(2, abs(old) // 4 + 1)))]
        new = self.r.pick(choices)
        if new == old:
            new = old + 1
        lines[i] = m.group(1) + str(new) + m.group(6)
        return "\n".join(lines), ("tweak", name, (old, new))

    def op_retune(self, path, text):
        """Changes every number of one block of constants: a diff of several lines with changed words."""
        blocks = self.blocks(text)
        cands = [i for i, b in enumerate(blocks) if b.startswith("#define") and len(b.split("\n")) >= 3 and "_BUFFER_SIZE" not in b]
        if not cands:
            return None
        i = self.r.pick(cands)
        lines = blocks[i].split("\n")
        for k, line in enumerate(lines):
            m = re.match(r"(#define\s+\w+\s+)(\d+)$", line)
            if not m:
                return None
            old = int(m.group(2))
            new = max(1, old * 3 // 2 + 1 + self.r.below(3)) if self.r.chance(0.5) else max(1, old // 2 + self.r.below(3))
            if new == old:
                new = old + 2
            lines[k] = m.group(1) + str(new)
        blocks[i] = "\n".join(lines)
        name = re.match(r"#define\s+(\w+?)_(?:TIMEOUT|RETRIES|SETTLE)", lines[0])
        return self.join(blocks), ("retune", (name.group(1) if name else "timings"), None)

    def op_logline(self, path, text):
        lang = FILES[path][0]
        if lang not in ("c", "py", "js"):
            return None
        blocks = self.blocks(text)
        cands = []
        for bi, b in enumerate(blocks):
            lines = b.split("\n")
            if lang == "c" and lines[0].startswith("static") and "(" in lines[0] and lines[-1] == "}" and len(lines) > 4:
                cands.append(bi)
            if lang == "py" and lines[0].startswith("def ") and len(lines) > 2:
                cands.append(bi)
            if lang == "js" and "function" in lines[0] and lines[-1] == "}" and len(lines) > 3:
                cands.append(bi)
        if not cands:
            return None
        bi = self.r.pick(cands)
        lines = blocks[bi].split("\n")
        m = re.search(r"(\w+)\(", lines[0] if lang != "py" else lines[0].replace("def ", ""))
        fn = m.group(1) if m else "step"
        if lang == "c":
            new = '    log_debug("%s: done");' % fn
            lines.insert(len(lines) - 1, new)
        elif lang == "py":
            lines.insert(1, '    logging.getLogger(__name__).debug("%s called")' % fn)
        else:
            lines.insert(len(lines) - 1, '  console.debug("%s done");' % fn)
        blocks[bi] = "\n".join(lines)
        return self.join(blocks), ("log", fn, None)

    def op_remove(self, path, text):
        lang = FILES[path][0]
        blocks = self.blocks(text)
        if len(blocks) < 6:
            return None
        cands = [i for i, b in enumerate(blocks) if i > 1 and (lang != "md" or b.startswith("## ")) and not b.startswith("#define") and "_REFRESH" not in b
                 and "_MAX_AGE" not in b and "_TIMEOUT" not in b]
        if not cands:
            return None
        i = self.r.pick(cands)
        first = blocks[i].split("\n")
        name = first[0][:30]
        for line in first:
            if lang == "py":
                m = re.match(r"def (\w+)", line)
            elif lang == "css":
                m = re.match(r"(\.[\w-]+)", line)
            else:
                m = re.match(r"[^\s#].*?(\w+)\(", line)
            if m:
                name = m.group(1)
                break
        if lang == "md":
            name = first[0].lstrip("# ")
        del blocks[i]
        return self.join(blocks), ("remove", name, None)

    # ---- messages ----

    def subject_options(self, area, op, path, fix):
        """Candidate subjects (plain sentences, none cut) for one change."""
        what, name, extra = op
        stem = os.path.basename(path)
        base = stem.split(".")[0]
        if what in ("add", "improve"):
            noun, tpl = extra
            np_ = NOUN_PHRASE[noun]
            bank = (IMPROVE_FIX if fix else IMPROVE).get(tpl) if what == "improve" else (ADD_FIX if fix else ADD).get(tpl)
            if not bank:
                bank = ADD[tpl]
            return [p.format(np=np_) for p in bank]
        if what == "tweak":
            old, new = extra
            verb = "Raise" if new > old else "Lower"
            return ["%s the %s to %d" % (verb, humanise_constant(name), new)]
        if what == "retune":
            noun = noun_of(name)
            thing = NOUN_PHRASE[noun] if noun else "sensor"
            if fix:
                return ["Fix %s timeouts on cold starts" % thing, "Give %s more time to settle in the cold" % thing]
            return ["Retune the %s timings" % thing, "Retune %s timeouts after the field test" % thing]
        if what == "log":
            noun = noun_of(name)
            role = role_of(name)
            if noun:
                thing = NOUN_PHRASE[noun] + ((" " + role) if role else "")
                return ["Log when the %s runs" % thing, "Add debug output to the %s" % thing, "Add trace output to the %s" % thing]
            return ["Add debug output to %s" % stem, "Log the main steps of %s" % stem]
        # remove
        if area == "docs":
            noun = noun_of(name)
            thing = (NOUN_PHRASE[noun] + " readings") if noun else name.lower()
            return ["Remove the %s section" % thing, "Drop the outdated %s section" % thing]
        noun = noun_of(name)
        role = role_of(name)
        if noun and role:
            thing = NOUN_PHRASE[noun] + " " + role
            return ["Remove the unused %s" % thing, "Drop the %s: nothing calls it" % thing, "Remove the old %s" % thing]
        return ["Remove dead code from %s" % stem, "Clean up unused code in %s" % stem]

    def message_for(self, area, kind, op, path, branch_kind, fix, release=None):
        r = self.r
        stem = os.path.basename(path).split(".")[0]
        options = self.subject_options(area, op, path, fix)
        chosen = None
        tried = []
        for _ in range(16):
            subject = r.pick(options)
            roll = r.below(100)
            suffix = ""
            if release:
                pass
            elif roll < 11 and area != "docs":
                subject = AREA_PREFIX[area] + ": " + decap(subject)
            elif roll < 17 and stem in SCOPE_STEMS and stem.replace("_", " ") not in subject.lower():
                subject = stem + ": " + decap(subject)
            elif roll < 24:
                suffix = " (#%d)" % (100 + r.below(900))
            head = "Backport to %s: " % release if release else ""
            full = head + (decap(subject) if release else subject) + suffix
            if len(full) > 64:
                full = head + (decap(subject) if release else subject)
            if len(full) > 68:
                continue
            tried.append(full)
            if self.subjects[full] == 0:
                chosen = full
                break
        if chosen is None:
            for full in tried:
                if self.subjects[full] < 2:
                    chosen = full
                    break
        if chosen is None:
            chosen = tried[0] if tried else (("Backport to %s: " % release if release else "") + "Tidy " + stem)
            chosen = self.unique(chosen)
        body = ""
        if r.chance(0.3):
            body = "\n\n" + r.pick(REASONS[area])
            if fix and r.chance(0.5):
                body += "\n\nFixes #%d" % (100 + r.below(900))
            elif r.chance(0.2):
                body += "\n\nRefs: #%d" % (100 + r.below(900))
        return chosen + body

    def unique(self, subject):
        """A subject that is used fewer than twice: a reference to an issue makes it different."""
        while self.subjects[subject] >= 2:
            self.issue_number += 7
            core = re.sub(r" \(#\d+\)$", "", subject)
            subject = "%s (#%d)" % (core, self.issue_number)
        return subject

    # ---- one ordinary commit on a branch ----

    def pick_files(self, area):
        pool = [(p, spec[5]) for p, spec in FILES.items() if spec[4] == area]
        return pool

    def ordinary_commit(self, b, direct=False):
        area = b.area if self.r.chance(0.85) else self.r.pick(self.areas)
        if self.r.chance(0.08):
            area = "docs" if "docs" in self.areas else area
        if area not in self.areas:
            area = self.areas[0]
        who = self.author_of(area, None if b.kind in ('main', 'release') else b.owner)
        for _ in range(14):
            pool = []
            for path, w in self.pick_files(area):
                if path == LONG_NEW:
                    continue
                if path == LONG_OLD:
                    if LONG_NEW in b.state:
                        path = LONG_NEW
                    elif b.kind != "main":
                        continue
                if path not in b.state:
                    continue
                if b.files and path in b.files:
                    w = w * 4
                pool.append((path, w))
            if not pool:
                area = self.r.pick(self.areas)
                continue
            path = self.r.weighted(pool)
            if path in (LONG_OLD, LONG_NEW) and self.r.chance(0.3):
                # a cross-team fix: the long file has many hands
                who = self.author_of(self.r.pick(self.areas), None)
            text = b.state[path]
            op = self.r.weighted([("add", 12), ("improve", 7), ("tweak", 1), ("log", 3), ("remove", 3), ("retune", 1)])
            fn = {"add": self.op_add, "improve": self.op_improve, "tweak": self.op_tweak, "log": self.op_logline, "remove": self.op_remove, "retune": self.op_retune}[op]
            res = fn(path, text)
            if res is None:
                continue
            new_text, desc = res
            changes = {path: new_text}
            b.state[path] = new_text
            fix = b.name.startswith("fix/") or (b.kind == "release")
            release = b.name.split("/", 1)[1] if b.kind == "release" else None
            msg = self.message_for(area, b.kind, desc, path, b.kind, fix, release)
            # sometimes a second file changes with it (a test or a doc)
            if self.r.chance(0.18) and area in ("gateway", "firmware", "dashboard"):
                other = "docs/protocol.md" if "docs" in self.areas and "docs/protocol.md" in b.state else None
                if other and not b.name.startswith("docs"):
                    res2 = self.op_add(other, b.state[other])
                    if res2 and res2[0] != b.state[other]:
                        b.state[other] = res2[0]
                        changes[other] = res2[0]
            self.commit(b, who, msg, changes)
            b.made += 1
            return
        # nothing worked: a tiny version note keeps the history moving
        self.tiny_commit(b, who)

    def sweep_commit(self, b):
        """One commit that adds the same sensor to many files of every area: a change of 6 to 12 files."""
        noun = ["uv_index", "lux", "soil_moisture", "dew_point", "pm25", "lightning_dist", "cloud_base"][self.sweeps % 7]
        self.sweeps += 1
        who = self.author_of(self.areas[0], None)
        changes = {}
        for path in sorted(FILES):
            if path == LONG_OLD or path == LONG_NEW:
                path = LONG_NEW if LONG_NEW in b.state else LONG_OLD
                if b.kind != "main":
                    continue
            if path not in b.state or FILES[path][4] not in self.areas or "tests" in path:
                continue
            if self.r.chance(0.55):
                continue
            res = self.op_add(path, b.state[path], noun)
            if res and res[0] != b.state[path]:
                changes[path] = res[0]
        if len(changes) < 3:
            return self.tiny_commit(b, who)
        b.state.update(changes)
        msg = "Support %s readings end to end\n\nThe station sends it, the gateway decodes and stores it, and the dashboard\nshows it. The sensor is optional: stations without it report nothing." % NOUN_PHRASE[noun]
        self.commit(b, who, msg, changes)
        b.made += 1

    def tiny_commit(self, b, who):
        """A one-line change that always works: a new line in .gitignore, or the radio channel."""
        if "firmware" in self.areas and self.r.chance(0.4):
            path = "firmware/include/config.h"
            text = re.sub(r"(RADIO_CHANNEL )(\d+)", lambda m: m.group(1) + str((int(m.group(2)) % 12) + 1), b.state[path])
            msg = "Use radio channel %s to avoid the neighbour's mesh" % re.search(r"RADIO_CHANNEL (\d+)", text).group(1)
        else:
            path = ".gitignore"
            ext = self.r.pick(["log", "tmp", "bak", "orig", "swp", "out", "pyc", "map", "lst", "dump"])
            line = "*.%s" % ext
            if line in b.state[path].split("\n"):
                line = "*.%s%d" % (ext, self.commits)
            text = b.state[path] + line + "\n"
            msg = "Ignore %s" % line
        b.state[path] = text
        self.commit(b, who, msg, {path: text})
        b.made += 1

    def big_commit(self, b, kind):
        who = self.author_of("firmware" if "firmware" in self.areas else self.areas[0], b.owner)
        if kind == 0 and "firmware" in self.areas:
            path = "firmware/src/tables/bme280_calibration.c"
            rows = []
            for i in range(380):
                rows.append("    { %d, %d, %d }," % (-400 + i * 3, 1000 + (i * 37) % 211, (i * 91) % 977))
            text = "#include \"tables.h\"\n\nconst struct cal_row BME280_CAL[] = {\n" + "\n".join(rows) + "\n};\n"
            msg = "Add calibration table for BME280 revision B\n\nGenerated from the bench measurements of March; the script is in\ndocs/calibration.md."
        else:
            path = "gateway/tests/fixtures/readings.csv" if "gateway" in self.areas else "dashboard/src/fixtures.js"
            rows = ["station,ts,kind,value"]
            for i in range(420):
                rows.append("aurora-%02d,%d,%s,%.1f" % (i % 7, 1651000000 + i * 600, NOUNS[i % 5], 10 + ((i * 13) % 211) / 10.0))
            text = "\n".join(rows) + "\n"
            msg = "Add real readings from the field test as fixtures"
        b.state[path] = text
        self.commit(b, who, msg, {path: text})
        b.made += 1

    # ---- the whole history ----

    def scaffold(self):
        r = self.r
        state = {}
        for path, text in SCAFFOLD_EXTRA.items():
            top = path.split("/")[0]
            if top in ("firmware", "gateway", "dashboard") and top not in self.areas:
                continue
            state[path] = text
        for path, spec in FILES.items():
            if spec[4] not in self.areas or path == LONG_NEW:
                continue
            lang, templates, nouns, head, area, _ = spec
            blocks = [list(head)]
            if lang == "c":
                blocks.append(["#define %s_BUFFER_SIZE 64" % os.path.basename(path).split(".")[0].upper()])
            text = "\n\n".join("\n".join(bl) for bl in blocks) + "\n"
            state[path] = text
        # a first few blocks in every file
        for path in sorted(state):
            if path in FILES:
                for _ in range(2):
                    res = self.op_add(path, state[path])
                    if res:
                        state[path] = res[0]
        root = Branch("main", None, state, None, 0, self.areas[0], "main", 10 ** 9, [])
        self.emit_commit_root(root, state)
        self.branches.append(root)
        self.main = root
        return root

    def emit_commit_root(self, b, state):
        epoch = int(calendar.timegm(START.timetuple()))
        msg = "Initial import of the station firmware and gateway" if "firmware" in self.areas else "Initial import"
        self.commit(b, 0, msg + "\n\nThe code that ran on the first three prototype stations, cleaned up for\nthe public repository.", dict(state), epoch=epoch)

    def spawn(self, parent, name, area, kind, owner, planned):
        files = [p for p, spec in FILES.items() if spec[4] == area and p in parent.state]
        files = files[:3] if len(files) > 3 else files
        b = Branch(name, parent, dict(parent.state), parent.tip, owner, area, kind, planned, [])
        # a few favourite files
        for _ in range(3):
            if files:
                b.files.append(self.r.pick(files))
        b.pre_rename = (LONG_OLD in b.state)
        b.marks = [parent.tip]
        b.fork_tip = parent.tip
        self.branches.append(b)
        return b

    def merge(self, b, into, style):
        base = b.base_state
        target = into
        changes = {}
        deletes = []
        for path, text in b.state.items():
            if base.get(path) != text:
                if target.state.get(path) == base.get(path) or path not in target.state or True:
                    # the merge keeps the target's version if the target changed it too
                    if target.state.get(path) == base.get(path) or path not in base:
                        changes[path] = text
        for path in base:
            if path not in b.state and path in target.state and target.state[path] == base[path]:
                deletes.append(path)
        for path, text in changes.items():
            target.state[path] = text
        for path in deletes:
            del target.state[path]
        self.pr_number += 1 + self.r.below(3)
        owner_name = AUTHORS[b.owner][0]
        if style == 0:
            msg = "Merge branch '%s' into %s" % (b.name, into.name)
        elif style == 1:
            msg = "Merge pull request #%d from aurora-station/%s\n\n%s" % (self.pr_number, b.name, self.title_of(b))
        else:
            msg = "Merge %s into %s\n\n%s" % (b.name, into.name, self.title_of(b))
        who = self.author_of(into.area, into.owner if into.kind == "main" else b.owner)
        self.commit(into, who, msg, changes, deletes=deletes, merge_with=b.tip)
        into.made += 1
        b.live = False

    def title_of(self, b):
        thing = b.name.split("/", 1)[-1].replace("-", " ")
        kind = b.name.split("/", 1)[0]
        if kind == "fix":
            return "Fix: %s" % thing
        if kind == "docs":
            return "Docs: %s" % thing
        return thing[0].upper() + thing[1:]

    def release(self, name, annotated):
        """A release commit on main: version bumps and a changelog entry (small diff)."""
        b = self.main
        who = 0 if self.r.chance(0.6) else self.author_of("firmware", None)
        version = name[1:]
        changes = {}
        for path, pat in (("firmware/include/version.h", r'"[^"]*"'), ("gateway/pyproject.toml", None), ("dashboard/package.json", None)):
            if path not in b.state:
                continue
            text = b.state[path]
            if path.endswith("version.h"):
                text = re.sub(r'"[^"]*"', '"%s"' % version, text)
            elif path.endswith("pyproject.toml"):
                text = re.sub(r'version = "[^"]*"', 'version = "%s"' % version, text)
            else:
                text = re.sub(r'"version": "[^"]*"', '"version": "%s"' % version, text)
            b.state[path] = text
            changes[path] = text
        log = b.state.get("CHANGELOG.md", "# Changelog\n")
        entry = "\n## %s\n\n- %s\n- %s\n" % (name, self.r.pick(["Faster start-up on battery", "A new sample filter", "Safer radio retries", "Smaller database files", "A clearer dashboard"]),
                                                self.r.pick(["Fixes for the rain gauge", "Better handling of lost frames", "Station offsets in the API", "Wind readings in m/s"]))
        log = log.rstrip("\n") + "\n" + entry
        b.state["CHANGELOG.md"] = log
        changes["CHANGELOG.md"] = log
        self.commit(b, who, "Release %s" % name, changes)
        self.tags.append((name, b.tip, annotated, who, "Aurora Station %s" % name, self.last_epoch))

    def run(self):
        r = self.r
        main = self.scaffold()
        main.owner = 0
        live_transient = []
        releases = []
        done_tags = 0
        rename_at = int(self.total * 0.36)
        big_at = {int(self.total * f): i for i, f in enumerate((0.22, 0.51, 0.68, 0.83))}
        sweep_at = set(int(self.total * f) for f in (0.31, 0.47, 0.60, 0.74, 0.88, 0.93))
        keepers_todo = list(KEEPERS)
        keeper_start = int(self.total * 0.66)
        used_names = set()
        stash_ready = False
        while self.commits < self.total:
            self.step = self.commits
            x = float(self.commits) / float(self.total)
            # tags
            if done_tags < len(TAG_TIMES) and x >= TAG_TIMES[done_tags]:
                name = TAG_NAMES[done_tags]
                # release commit on main, the tag on it; a release branch may start here
                self.release(name, annotated=(done_tags % 2 == 0))
                if name in RELEASE_BRANCH_AT and "firmware" in self.areas:
                    rb = self.spawn(main, RELEASE_BRANCH_AT[name], "firmware", "release", 0, 10 ** 9)
                    rb.keep_ref = True
                    releases.append(rb)
                done_tags += 1
                continue
            # the rename of the long file, on main
            if not self.rename_done and self.commits >= rename_at and LONG_OLD in main.state and "firmware" in self.areas:
                self.rename_long(main)
                continue
            # a big commit now and then
            if self.commits in big_at and not any(bb.name for bb in ()):
                self.big_commit(main, big_at[self.commits] % 2)
                continue
            if self.commits in sweep_at:
                self.sweep_commit(main)
                continue
            roll = r.below(100)
            transient = [b for b in self.branches if b.live and b.kind == "feature"]
            keepers_live = [b for b in self.branches if b.live and b.kind == "keeper"]
            # keepers start late and are never merged
            if keepers_todo and self.commits >= keeper_start + len(KEEPERS) * 0 and r.chance(0.07) and x >= 0.55:
                name, area = keepers_todo.pop(0)
                if area in self.areas:
                    parent = main if r.chance(0.7) or not releases else r.pick(releases)
                    k = self.spawn(parent, name, area, "keeper", self.author_of(area, None), 10 ** 9)
                    keepers_live.append(k)
                    k.keep_ref = True
                    self.log.append(name)
                continue
            if roll < 9 and len(transient) < 8 and x < 0.97:
                area = r.weighted([(a, {"firmware": 4, "gateway": 4, "dashboard": 3, "docs": 1}[a]) for a in self.areas])
                kind = r.pick(["feature", "feature", "fix", "chore"]) if area != "docs" else "docs"
                things = [t for t in BRANCH_THINGS[area]]
                name = None
                for _ in range(6):
                    cand = "%s/%s" % (kind if kind != "chore" else "chore", r.pick(things))
                    if cand not in used_names and cand not in KEEPER_NAMES:
                        name = cand
                        break
                if name is None:
                    continue
                used_names.add(name)
                parent = main
                if r.chance(0.15) and releases:
                    parent = r.pick(releases)
                elif r.chance(0.12) and transient:
                    parent = r.pick(transient)
                b = self.spawn(parent, name, area, "feature", self.author_of(area, None), 2 + r.below(9))
                continue
            if roll < 22 and transient:
                # merge a finished branch
                done = [b for b in transient if b.made >= b.planned]
                if done:
                    b = r.pick(done)
                    into = b.parent if (b.parent is not None and b.parent.live) else main
                    if b.parent is not None and b.parent.kind == "feature" and b.parent.live:
                        into = b.parent
                    # a branch forked before the rename never merges into a tree that has it unless it left the file alone
                    self.merge(b, into, r.below(3))
                    b.live = False
                    if r.chance(0.18) and len(self.kept) < 4:
                        b.keep_ref = True
                        self.kept.append(b)
                    continue
            if roll < 26 and releases and x < 0.85:
                rb = r.pick(releases)
                if rb.live and rb.made < 5:
                    self.ordinary_commit(rb)
                    continue
            if roll < 28 and releases and x > 0.5:
                rb = r.pick(releases)
                if rb.made == 3 and getattr(rb, "merged_at", None) != rb.made:
                    rb.merged_at = rb.made
                    self.merge(rb, main, 0)
                    rb.live = True  # release branches live on
                    rb.base_state = dict(rb.state)
                    continue
            # an ordinary commit
            pool = [(main, 22)] + [(b, 5) for b in transient] + [(b, 6) for b in keepers_live]
            b = r.weighted(pool)
            self.ordinary_commit(b)
        for b in self.branches:
            if b.name == "feature/solar-forecast":
                self.forecast_commit(b)
        return main

    def forecast_commit(self, b):
        """The newest commit of the checked-out branch is the most visible row of every picture, so
        it is written by hand: a real, well-described change to the chart."""
        path = "dashboard/src/chart.js"
        if path not in b.state:
            return
        self.step = self.total - 1
        name, lines = j_series(self.r, "pressure")
        blocks = self.blocks(b.state[path])
        blocks.append("\n".join(lines))
        text = self.join(blocks)
        b.state[path] = text
        msg = ("Chart the pressure trend beside the forecast\n\nThe forecast card compares its prediction with the trend the station "
               "measured over\nthe last six hours, so both lines need the same time axis.")
        self.commit(b, self.author_of("dashboard", None), msg, {path: text})
        b.made += 1

    def rename_long(self, main):
        old, new = LONG_OLD, LONG_NEW
        text = main.state.pop(old)
        main.state[new] = text
        self.long_path = new
        self.rename_done = True
        who = self.author_of("firmware", None)
        msg = "Rename sampler.c to sampling.c\n\nThe file now holds the whole sampling loop, not only the timer, so\nthe old name was misleading."
        self.commit(main, who, msg, {}, renames=[(old, new)])
        main.made += 1


# --------------------------------------------------------------------------------------------
# The whole run.
# --------------------------------------------------------------------------------------------

GIT_ENV = {
    "GIT_CONFIG_GLOBAL": os.devnull,
    "GIT_CONFIG_NOSYSTEM": "1",
    "GIT_TERMINAL_PROMPT": "0",
    "LC_ALL": "C",
}


def git(folder, *args, **kw):
    env = dict(os.environ)
    env.update(GIT_ENV)
    env.update(kw.pop("env", {}))
    input_bytes = kw.pop("input", None)
    result = subprocess.run(["git", "-C", folder] + list(args), env=env, input=input_bytes,
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False)
    if result.returncode != 0:
        raise RuntimeError("git %s failed: %s" % (" ".join(args), result.stderr.decode("utf-8", "replace")))
    return result.stdout.decode("utf-8", "replace")


def iso(dt):
    return dt.strftime("%Y-%m-%dT%H:%M:%S+0000")


def build(folder, profile, total):
    b = Builder(profile, total)
    main = b.run()
    r = b.r

    # ---- refs ----
    stream = b.out
    heads = {}
    for br in b.branches:
        if br.kind == "main" or br.keep_ref:
            heads[br.name] = br
    # long-lived feature branches that are still going (kept after the merge are kept too)
    keepers = [br for br in b.branches if br.kind == "keeper"]
    # extra commits that exist only on a remote: the remote is ahead of the local branch
    remote_only = {}
    for br in keepers[:4] + [br for br in b.branches if br.kind == "release"][:1]:
        n = 1 + r.below(3)
        tip = br.tip
        scratch = Branch(br.name, None, dict(br.state), tip, br.owner, br.area, "feature", 0, [])
        scratch.marks = [tip]
        for _ in range(n):
            b.step = int(total * 0.995)
            b.ordinary_commit(scratch)
        remote_only[br.name] = scratch.tip

    lines = []
    def ref(name, mark):
        lines.append("reset %s\nfrom :%d\n\n" % (name, mark))

    for name, br in sorted(heads.items()):
        ref("refs/heads/" + name, br.tip)

    # remote-tracking refs: origin follows what was pushed, upstream is the shared fork
    def behind(br, n):
        marks = br.marks
        return marks[max(0, len(marks) - 1 - n)]

    ref("refs/remotes/origin/main", behind(main, 3))
    ref("refs/remotes/upstream/main", behind(main, 11))
    for name, br in sorted(heads.items()):
        if name == "main":
            continue
        if name in remote_only:
            ref("refs/remotes/origin/" + name, remote_only[name])
        elif br.kind == "release":
            ref("refs/remotes/origin/" + name, br.tip)
            ref("refs/remotes/upstream/" + name, behind(br, 1))
        elif br.kind == "keeper":
            if r.chance(0.6):
                ref("refs/remotes/origin/" + name, behind(br, r.below(2)))
        elif r.chance(0.5):
            ref("refs/remotes/origin/" + name, br.tip)
    # a branch somebody else pushed that nobody has locally
    other = [br for br in b.branches if br.kind == "feature" and not br.live][-3:]
    for br in other[:2]:
        ref("refs/remotes/origin/" + br.name, br.tip)
    if other:
        ref("refs/remotes/upstream/" + other[-1].name, other[-1].tip)

    for name, mark, annotated, who, message, tag_epoch in b.tags:
        if annotated:
            lines.append("tag %s\nfrom :%d\ntagger %s\n" % (name, mark, b.person(who, tag_epoch)))
            raw = message.encode("utf-8")
            lines.append("data %d\n%s\n" % (len(raw), message))
        else:
            ref("refs/tags/" + name, mark)

    # ---- git ----
    os.makedirs(folder)
    git(folder, "init", "-q", "-b", "main")
    git(folder, "config", "user.name", "Elena Voss")
    git(folder, "config", "user.email", "elena.voss@" + DOMAIN)
    git(folder, "config", "commit.gpgsign", "false")
    git(folder, "config", "core.autocrlf", "false")
    git(folder, "config", "gc.auto", "0")
    payload = b"".join(b.out) + "".join(lines).encode("utf-8") + b"done\n"
    git(folder, "fast-import", "--quiet", "--force", "--done", input=payload)
    git(folder, "update-ref", "-d", "refs/heads/_import")

    remote_name = os.path.basename(folder.rstrip("/"))
    git(folder, "config", "remote.origin.url", "https://git.%s/%s.git" % (DOMAIN, remote_name))
    git(folder, "config", "remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*")
    git(folder, "config", "remote.upstream.url", "https://git.%s/shared/%s.git" % (DOMAIN, remote_name))
    git(folder, "config", "remote.upstream.fetch", "+refs/heads/*:refs/remotes/upstream/*")
    git(folder, "symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main")
    refs = git(folder, "for-each-ref", "--format=%(refname)").split()
    for name in sorted(heads):
        if "refs/remotes/origin/" + name in refs:
            git(folder, "config", "branch.%s.remote" % name, "origin")
            git(folder, "config", "branch.%s.merge" % name, "refs/heads/" + name)

    # ---- the work tree, stashes and the uncommitted change ----
    work_branch = "feature/solar-forecast" if "feature/solar-forecast" in heads else "main"
    if profile != "station":
        work_branch = "main"
    git(folder, "reset", "-q", "--hard", "main")
    stash_dates = ["2026-12-07T15:12:00+0100", "2026-12-08T10:41:00+0100", "2026-12-09T17:26:00+0100"]
    if profile == "station":
        stash_specs = [
            ("feature/lora-mesh", "firmware/src/radio.c", "WIP: mesh neighbour table, not building yet"),
            ("feature/export-csv", "gateway/aurora_gateway/api.py", "Try streaming the export instead of building it in memory"),
            ("main", "dashboard/src/theme.css", "Spacing experiment for the station cards"),
        ]
        for (branch, path, msg), when in zip(stash_specs, stash_dates):
            if branch not in heads:
                branch = "main"
            git(folder, "checkout", "-q", branch)
            full = os.path.join(folder, path)
            if not os.path.exists(full):
                path = [p for p in FILES if os.path.exists(os.path.join(folder, p))][0]
                full = os.path.join(folder, path)
            with open(full, "a", encoding="utf-8") as f:
                f.write("\n/* %s */\n" % msg if path.endswith((".c", ".css")) else "\n# %s\n" % msg)
            env = {"GIT_AUTHOR_NAME": "Elena Voss", "GIT_AUTHOR_EMAIL": "elena.voss@" + DOMAIN, "GIT_COMMITTER_NAME": "Elena Voss",
                   "GIT_COMMITTER_EMAIL": "elena.voss@" + DOMAIN, "GIT_AUTHOR_DATE": when, "GIT_COMMITTER_DATE": when}
            git(folder, "stash", "push", "-q", "-m", msg, env=env)
    git(folder, "checkout", "-q", work_branch)
    # the uncommitted change: two modified files (one staged) and a new file
    env = {"GIT_AUTHOR_NAME": "Elena Voss", "GIT_AUTHOR_EMAIL": "elena.voss@" + DOMAIN, "GIT_COMMITTER_NAME": "Elena Voss",
           "GIT_COMMITTER_EMAIL": "elena.voss@" + DOMAIN}
    changed = []
    for path in ("dashboard/src/chart.js", "dashboard/src/app.js", "gateway/aurora_gateway/api.py", "docs/protocol.md", "README.md"):
        full = os.path.join(folder, path)
        if os.path.exists(full) and len(changed) < 2:
            with open(full, "r", encoding="utf-8") as f:
                text = f.read()
            if path.endswith(".js"):
                text = text.replace("export", "export", 1) + "\n// TODO: smooth the forecast line before drawing it\n"
            elif path.endswith(".py"):
                text = text + "\n\n# TODO: page the export in chunks of 5000 rows\n"
            else:
                text = text + "\nSee also the forecast notes.\n"
            with open(full, "w", encoding="utf-8") as f:
                f.write(text)
            changed.append(path)
    if changed:
        git(folder, "add", changed[0])
    notes = "notes" if profile == "station" else "docs"
    os.makedirs(os.path.join(folder, notes), exist_ok=True)
    with open(os.path.join(folder, notes, "forecast-todo.md"), "w", encoding="utf-8") as f:
        f.write("# Forecast card\n\n- compare against the station's own pressure trend\n- show the confidence band\n- decide what to do when the gateway is offline\n")

    return summary(folder)


def summary(folder):
    head = git(folder, "rev-parse", "HEAD").strip()
    branch = git(folder, "symbolic-ref", "--short", "HEAD").strip()
    count = int(git(folder, "rev-list", "--count", "--all").strip())
    local = [x for x in git(folder, "for-each-ref", "--format=%(refname:short)", "refs/heads").split("\n") if x]
    remote = [x for x in git(folder, "for-each-ref", "--format=%(refname:short)", "refs/remotes").split("\n") if x and not x.endswith("/HEAD")]
    tags = [x for x in git(folder, "for-each-ref", "--format=%(refname:short)", "refs/tags").split("\n") if x]
    stashes = [x for x in git(folder, "stash", "list", "--format=%H").split("\n") if x]
    authors = sorted(set(a for a in git(folder, "log", "--all", "--format=%an").split("\n") if a))
    status = [x for x in git(folder, "status", "--porcelain").split("\n") if x]
    return {
        "head": head,
        "branch": branch,
        "commits": count,
        "local_branches": len(local),
        "remote_branches": len(remote),
        "remotes": sorted(set(x.split("/")[0] for x in remote)),
        "tags": len(tags),
        "stashes": len(stashes),
        "authors": len(authors),
        "uncommitted_paths": len(status),
        "long_file": LONG_NEW if os.path.exists(os.path.join(folder, LONG_NEW)) else None,
    }


def main(argv):
    parser = argparse.ArgumentParser(description="Builds the invented demo repository (see the file's header).")
    parser.add_argument("folder", help="the new folder (must not exist); name it aurora-station")
    parser.add_argument("--profile", choices=sorted(PROFILES), default="station")
    parser.add_argument("--commits", type=int, default=None, help="the number of commits made by the generator (default per profile)")
    parser.add_argument("--quiet", action="store_true", help="print nothing but the JSON line")
    args = parser.parse_args(argv)
    folder = os.path.abspath(args.folder)
    if os.path.exists(folder):
        print("make-demo-repo: %s exists already" % os.path.basename(folder), file=sys.stderr)
        return 2
    total = args.commits or {"station": 600, "dashboard": 90, "gateway": 110}[args.profile]
    result = build(folder, args.profile, total)
    print(json.dumps(result, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
