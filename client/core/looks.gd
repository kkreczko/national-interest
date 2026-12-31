class_name Looks
extends RefCounted

const FACES := {
	"ui": ["FiraSans-Regular.ttf", {"lnum": 1, "tnum": 1}],
	"ui_medium": ["Jost-Medium.ttf", {"tnum": 1}, [-2, -2]],
	"ui_bold": ["Jost-Bold.ttf", {"tnum": 1}, [-2, -2]],
	"condensed": "ui_medium",
	"condensed_bold": "ui_bold",
	"hero": ["Jost-Heavy.ttf", {"tnum": 1}, [-4, -4]],
	"caps": "ui_medium",
	"caps_bold": "ui_bold",
	"serif": "ui",
	"serif_bold": "ui_bold",
	"serif_italic": "ui",
}

const TONES := {
	"INK": "f1e7d3", "PAPER": "17130f", "PAPER_DIM": "30281f", "DESK_DEEP": "17130f", "SEA": "172a2d", "SEA_DEEP": "172a2d",
	"TEXT": "f1e7d3", "TEXT_DIM": "c0b6a6", "SHEET": "231d18", "CARD": "30281f", "RULE": "7d7264", "EDGE": "00000000",
	"RED": "ff9079", "GREEN": "b4e07f", "AMBER": "f1e7d3", "BLUE": "f1e7d3",
	"NIGHT": "231d18", "NIGHT_RULE": "463b2f", "IVORY": "f1e7d3", "IVORY_DIM": "c0b6a6", "BRASS": "f1e7d3", "BRIGHT_RED": "ff9079",
	"HOT": "f1e7d3", "OVER": "17130f", "SAID": "f1e7d3", "SAID_TEXT": "17130f", "HEARD": "30281f", "WARNED": "17130f", "SHADE": "17130fb8", "PALE": "f1e7d3",
}

const FILLS := {"RED": "f2603f"}

const SIZES := {"13": 13, "14": 13, "15": 15, "16": 15, "17": 15, "18": 18, "19": 18, "20": 18, "21": 18, "23": 22, "24": 22, "26": 22, "title": 32, "heading": 18, "stat": 22, "tab": 15, "figure": 22, "lead": 48}

const PLATES := {
	"sheet": ["231d18", "f1e7d3", [0, 4, 0, 0], 0, [28, 22]],
	"window": ["231d18", "f1e7d3", [0, 4, 0, 0], 0, [36, 26]],
	"card": ["30281f", "30281f", [0, 0, 0, 0], 0],
	"block": ["30281f", "30281f", [0, 0, 0, 0], 0, [16, 12]],
	"dark": ["30281f", "f1e7d3", [0, 0, 0, 0], 0],
	"button": ["00000000", "7d7264", [2, 2, 2, 2], 0, [13, 5]],
	"button_hover": ["463b2f", "f1e7d3", [2, 2, 2, 2], 0, [13, 5]],
	"button_down": ["f1e7d3", "f1e7d3", [2, 2, 2, 2], 0, [13, 5]],
	"button_off": ["00000000", "463b2f", [2, 2, 2, 2], 0, [13, 5]],
	"field": ["17130f", "7d7264", [2, 2, 2, 2], 0],
	"field_focus": ["17130f", "f1e7d3", [2, 2, 2, 2], 0],
	"primary": ["f1e7d3", "f1e7d3", [2, 2, 2, 2], 0, [15, 6]],
	"primary_hover": ["fdf8ee", "fdf8ee", [2, 2, 2, 2], 0, [15, 6]],
	"seal": ["f1e7d3", "f1e7d3", [2, 2, 2, 2], 0, [15, 6]],
	"seal_hover": ["fdf8ee", "fdf8ee", [2, 2, 2, 2], 0, [15, 6]],
	"alarm": ["f2603f", "f2603f", [0, 0, 0, 0], 0],
	"dark_button": ["00000000", "7d7264", [2, 2, 2, 2], 0, [13, 5]],
	"dark_hover": ["463b2f", "f1e7d3", [2, 2, 2, 2], 0, [13, 5]],
	"band": ["17130f", "17130f", [0, 0, 0, 0], 0],
	"drawer": ["231d18", "231d18", [0, 0, 0, 0], 0],
}

const FORM := {"section": 3.0, "bar": 13, "faces": "463b2f", "stat": 118.0}

const SERIES := ["f1e7d3", "e2a22b", "5db9a0", "628cd2", "c27298"]

const STEPS := ["4a9682", "7fd0ba", "f1e7d3"]

const RAMPS := {
	"cool": ["34343a", "33506b", "3f73a3", "5f9bcf", "9cc6ea", "e6f1f7"],
	"hot": ["3a3230", "6d3529", "a8432c", "de5f3a", "f79a6b", "fde0c0"],
	"warm": ["4f8fd8", "4d6f97", "4a4643", "9a6236", "de8a35", "fbd08a"],
	"split": ["f2603f", "a94f3a", "664037", "45413d", "3f5f57", "489682", "7fe0c4"],
	"war": ["d8583e", "45413d", "4f8fd8"],
}

const LAND := {
	"land": "463b2f", "border": "f1e7d3", "within": "f1e7d3", "coast": "f1e7d3", "mark": "f1e7d3",
	"border_width": 1.0, "within_width": 0.8, "within_ink": 0.5, "within_band": 3.0, "within_wash": 0.2, "coast_width": 1.0, "loose": 0.04, "most": 32.0, "river": 0.3, "regions": 320.0,
	"inks": ["7e4238", "7d583a", "605f3c", "47593f", "4a5865", "5f4356", "365953"], "mine": ["a23c2b", "965624", "6c6724", "3f7038", "3b6590", "84406f", "1d7067"],
}

const INKS := {"state": "f1e7d3", "economy": "e2a22b", "society": "5db9a0", "world": "628cd2", "force": "c27298", "record": "c0b6a6", "wall": "f1e7d3"}
