class_name Looks
extends RefCounted

const KEPT := {"classic": "", "night": "d"}

const FACES := {
	"": {
		"ui": ["AlegreyaSans-Regular.ttf", {"lnum": 1, "tnum": 1}],
		"ui_medium": ["AlegreyaSans-Medium.ttf", {"lnum": 1, "tnum": 1}],
		"ui_bold": ["AlegreyaSans-Bold.ttf", {"lnum": 1, "tnum": 1}],
		"condensed": "ui_medium",
		"condensed_bold": "ui_bold",
		"hero": "ui_bold",
		"caps": ["AlegreyaSC-Regular.ttf"],
		"caps_bold": ["AlegreyaSC-Bold.ttf"],
		"serif": ["Vollkorn-Variable.ttf", 400],
		"serif_bold": ["Vollkorn-Variable.ttf", 750],
		"serif_italic": ["Vollkorn-Italic-Variable.ttf", 400],
	},
	"a": {
		"ui": ["FiraSans-Regular.ttf", {"lnum": 1, "tnum": 1}],
		"ui_medium": ["FiraSans-Medium.ttf", {"lnum": 1, "tnum": 1}],
		"ui_bold": ["FiraSans-SemiBold.ttf", {"lnum": 1, "tnum": 1}],
		"condensed": "ui",
		"condensed_bold": "ui_medium",
		"hero": "ui",
		"caps": "ui",
		"caps_bold": "ui_bold",
		"serif": "ui",
		"serif_bold": "ui_bold",
		"serif_italic": "ui",
	},
	"b": {
		"ui": ["Barlow-Regular.ttf", {"tnum": 1}],
		"ui_medium": ["Barlow-Medium.ttf", {"tnum": 1}],
		"ui_bold": ["Barlow-SemiBold.ttf", {"tnum": 1}],
		"condensed": ["BarlowCondensed-Medium.ttf", {"tnum": 1}],
		"condensed_bold": ["BarlowCondensed-SemiBold.ttf", {"tnum": 1}],
		"hero": "condensed_bold",
		"caps": "condensed",
		"caps_bold": "condensed_bold",
		"serif": "ui",
		"serif_bold": "condensed_bold",
		"serif_italic": "ui",
	},
	"c": {
		"ui": ["Jost-Book.ttf", {"tnum": 1}, [-2, -2]],
		"ui_medium": ["Jost-Medium.ttf", {"tnum": 1}, [-2, -2]],
		"ui_bold": ["Jost-Bold.ttf", {"tnum": 1}, [-2, -2]],
		"condensed": "ui_medium",
		"condensed_bold": "ui_bold",
		"hero": ["Jost-Heavy.ttf", {"tnum": 1}, [-4, -4]],
		"caps": "ui_medium",
		"caps_bold": "hero",
		"serif": "ui",
		"serif_bold": "hero",
		"serif_italic": "ui",
	},
	"d": {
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
	},
}

const TONES := {
	"": {
		"INK": "1d2b33", "PAPER": "e6e6dc", "PAPER_DIM": "d3d5ca", "DESK_DEEP": "16232a", "SEA": "7f9ea6", "SEA_DEEP": "5f828d",
		"TEXT": "1e232a", "TEXT_DIM": "5d5b4c", "SHEET": "d4d0bc", "CARD": "c7c2ac", "RULE": "8d8669", "EDGE": "8d8669",
		"RED": "96281b", "GREEN": "3d6233", "AMBER": "875c0c", "BLUE": "284f6b",
		"NIGHT": "181e26", "NIGHT_RULE": "3e464e", "IVORY": "e8e2ce", "IVORY_DIM": "a9a692", "BRASS": "c79a4b", "BRIGHT_RED": "e0735a", "BRIGHT_GREEN": "9dbd7f",
		"HOT": "96281b", "TAB": "96281b", "OVER": "e8e2ce", "SAID": "1e3b50", "SAID_TEXT": "e8e2ce", "HEARD": "e0dcca", "WARNED": "e8e2ce", "SHADE": "181e2699",
	},
	"a": {
		"INK": "15191e", "PAPER": "ffffff", "PAPER_DIM": "eef1f4", "DESK_DEEP": "dfe4e9", "SEA": "dbe6ee", "SEA_DEEP": "c6d6e2",
		"TEXT": "15191e", "TEXT_DIM": "49515b", "SHEET": "ffffff", "CARD": "f2f4f6", "RULE": "c4cad1", "EDGE": "00000000",
		"RED": "a70227", "GREEN": "0a5e3c", "AMBER": "853d00", "BLUE": "17408b",
		"NIGHT": "ffffff", "NIGHT_RULE": "c4cad1", "IVORY": "15191e", "IVORY_DIM": "49515b", "BRASS": "17408b", "BRIGHT_RED": "a70227", "BRIGHT_GREEN": "0a5e3c",
		"HOT": "2f63c4", "TAB": "17408b", "OVER": "ffffff", "SAID": "17408b", "SAID_TEXT": "ffffff", "HEARD": "eef1f4", "WARNED": "ffffff", "SHADE": "e3e8eda8", "PALE": "ffffff",
	},
	"b": {
		"INK": "f5f5f5", "PAPER": "161616", "PAPER_DIM": "262626", "DESK_DEEP": "0c0c0c", "SEA": "2c3338", "SEA_DEEP": "242a2e",
		"TEXT": "f5f5f5", "TEXT_DIM": "b9b9b9", "SHEET": "1e1e1e", "CARD": "2b2b2b", "RULE": "6e6e6e", "EDGE": "00000000",
		"RED": "ff9d8f", "GREEN": "63d293", "AMBER": "ffb35c", "BLUE": "e2e2e2",
		"NIGHT": "161616", "NIGHT_RULE": "4a4a4a", "IVORY": "f5f5f5", "IVORY_DIM": "b9b9b9", "BRASS": "ffffff", "BRIGHT_RED": "ff9d8f", "BRIGHT_GREEN": "63d293",
		"HOT": "ffffff", "TAB": "f5f5f5", "OVER": "121212", "SAID": "e6e6e6", "SAID_TEXT": "121212", "HEARD": "333333", "WARNED": "121212", "SHADE": "00000014", "PALE": "ffffff",
	},
	"c": {
		"INK": "111111", "PAPER": "ffffff", "PAPER_DIM": "e4e6e8", "DESK_DEEP": "c9ced2", "SEA": "d3d8dc", "SEA_DEEP": "d3d8dc",
		"TEXT": "111111", "TEXT_DIM": "454545", "SHEET": "f1f2f3", "CARD": "ffffff", "RULE": "a9aeb3", "EDGE": "00000000",
		"RED": "a60015", "GREEN": "2c5c00", "AMBER": "883900", "BLUE": "1746a2",
		"NIGHT": "f1f2f3", "NIGHT_RULE": "a9aeb3", "IVORY": "111111", "IVORY_DIM": "454545", "BRASS": "111111", "BRIGHT_RED": "a60015", "BRIGHT_GREEN": "2c5c00",
		"HOT": "1746a2", "TAB": "111111", "OVER": "ffffff", "SAID": "111111", "SAID_TEXT": "ffffff", "HEARD": "ffffff", "WARNED": "ffffff", "SHADE": "ffffffa0", "PALE": "ffffff",
	},
	"d": {
		"INK": "f1e7d3", "PAPER": "17130f", "PAPER_DIM": "30281f", "DESK_DEEP": "17130f", "SEA": "172a2d", "SEA_DEEP": "172a2d",
		"TEXT": "f1e7d3", "TEXT_DIM": "c0b6a6", "SHEET": "231d18", "CARD": "30281f", "RULE": "7d7264", "EDGE": "00000000",
		"RED": "ff9079", "GREEN": "b4e07f", "AMBER": "f1e7d3", "BLUE": "f1e7d3",
		"NIGHT": "231d18", "NIGHT_RULE": "463b2f", "IVORY": "f1e7d3", "IVORY_DIM": "c0b6a6", "BRASS": "f1e7d3", "BRIGHT_RED": "ff9079", "BRIGHT_GREEN": "b4e07f",
		"HOT": "f1e7d3", "TAB": "f1e7d3", "OVER": "17130f", "SAID": "f1e7d3", "SAID_TEXT": "17130f", "HEARD": "30281f", "WARNED": "17130f", "SHADE": "17130fb8", "PALE": "f1e7d3",
	},
}

const FILLS := {
	"a": {"RED": "d22f4b", "GREEN": "1f8f5f", "AMBER": "e07a1f", "BLUE": "3a66b5"},
	"b": {"RED": "ff8375"},
	"c": {"RED": "d9142f", "GREEN": "4c9a0a", "AMBER": "f08a00"},
	"d": {"RED": "f2603f"},
}

const SIZES := {
	"a": {"13": 12, "14": 13, "15": 14, "16": 15, "17": 15, "18": 16, "19": 17, "20": 18, "21": 18, "23": 19, "24": 20, "26": 22, "title": 27, "heading": 18, "stat": 26, "tab": 15, "figure": 20},
	"b": {"13": 13, "14": 14, "15": 14, "16": 15, "17": 16, "18": 17, "21": 21, "title": 29, "heading": 21, "stat": 26, "tab": 17, "figure": 25},
	"c": {"13": 13, "14": 14, "15": 15, "16": 16, "17": 17, "title": 29, "heading": 22, "stat": 25, "tab": 16, "figure": 23},
	"d": {"13": 13, "14": 13, "15": 15, "16": 15, "17": 15, "18": 18, "19": 18, "20": 18, "21": 18, "23": 22, "24": 22, "26": 22, "title": 32, "heading": 18, "stat": 22, "tab": 15, "figure": 22, "lead": 48},
}

const ALIAS := {"block": "card", "window": "sheet", "alarm": "seal"}

const PLATES := {
	"a": {
		"sheet": ["ffffff", "c4cad1", [1, 1, 1, 1], 0, [30, 24]],
		"window": ["ffffff", "15191e", [1, 3, 1, 1], 0, [30, 20]],
		"card": ["ffffff", "8d959e", [1, 1, 1, 1], 0],
		"block": ["00000000", "8d959e", [0, 1, 0, 0], 0, [0, 10]],
		"dark": ["ffffff", "c4cad1", [1, 1, 1, 1], 0],
		"button": ["ffffff", "17408b", [1, 1, 1, 1], 2, [13, 5]],
		"button_hover": ["e6edf8", "17408b", [1, 1, 1, 1], 2, [13, 5]],
		"button_down": ["17408b", "17408b", [1, 1, 1, 1], 2, [13, 5]],
		"button_off": ["f2f4f6", "c4cad1", [1, 1, 1, 1], 2, [13, 5]],
		"field": ["ffffff", "8d959e", [1, 1, 1, 1], 0],
		"field_focus": ["ffffff", "17408b", [2, 2, 2, 2], 0],
		"primary": ["17408b", "17408b", [1, 1, 1, 1], 2, [15, 6]],
		"primary_hover": ["2352a8", "2352a8", [1, 1, 1, 1], 2, [15, 6]],
		"seal": ["17408b", "17408b", [1, 1, 1, 1], 2, [15, 6]],
		"seal_hover": ["2352a8", "2352a8", [1, 1, 1, 1], 2, [15, 6]],
		"alarm": ["b3062b", "b3062b", [0, 0, 0, 0], 0],
		"dark_button": ["ffffff", "8d959e", [1, 1, 1, 1], 2, [13, 6]],
		"dark_hover": ["e6edf8", "17408b", [1, 1, 1, 1], 2, [13, 6]],
		"band": ["ffffff", "15191e", [0, 0, 0, 2], 0],
		"rail": ["f2f4f6", "c4cad1", [0, 0, 1, 0], 0],
		"drawer": ["ffffff", "c4cad1", [0, 0, 1, 0], 0],
	},
	"b": {
		"sheet": ["1e1e1e", "1e1e1e", [0, 0, 0, 0], 0, [28, 22]],
		"window": ["1e1e1e", "6e6e6e", [1, 1, 1, 1], 0, [28, 20]],
		"card": ["262626", "262626", [0, 0, 0, 0], 0],
		"block": ["2b2b2b", "2b2b2b", [0, 0, 0, 0], 0, [14, 10]],
		"dark": ["1e1e1e", "1e1e1e", [0, 0, 0, 0], 0],
		"button": ["3a3a3a", "3a3a3a", [0, 0, 0, 0], 0, [14, 5]],
		"button_hover": ["525252", "525252", [0, 0, 0, 0], 0, [14, 5]],
		"button_down": ["f5f5f5", "f5f5f5", [0, 0, 0, 0], 0, [14, 5]],
		"button_off": ["262626", "262626", [0, 0, 0, 0], 0, [14, 6]],
		"field": ["121212", "121212", [0, 0, 0, 0], 0],
		"field_focus": ["121212", "b9b9b9", [0, 0, 0, 1], 0],
		"primary": ["f5f5f5", "f5f5f5", [0, 0, 0, 0], 0, [16, 5]],
		"primary_hover": ["ffffff", "ffffff", [0, 0, 0, 0], 0, [16, 5]],
		"seal": ["f5f5f5", "f5f5f5", [0, 0, 0, 0], 0, [16, 5]],
		"seal_hover": ["ffffff", "ffffff", [0, 0, 0, 0], 0, [16, 5]],
		"alarm": ["ff8375", "ff8375", [0, 0, 0, 0], 0],
		"dark_button": ["333333", "333333", [0, 0, 0, 0], 0, [14, 6]],
		"dark_hover": ["4a4a4a", "4a4a4a", [0, 0, 0, 0], 0, [14, 6]],
		"band": ["161616", "161616", [0, 0, 0, 0], 0],
		"rail": ["161616", "161616", [0, 0, 0, 0], 0],
		"drawer": ["1e1e1e", "1e1e1e", [0, 0, 0, 0], 0],
	},
	"c": {
		"sheet": ["f1f2f3", "111111", [0, 6, 0, 0], 0, [32, 24]],
		"window": ["f1f2f3", "111111", [3, 62, 3, 3], 0, [30, 12]],
		"card": ["ffffff", "111111", [2, 2, 2, 2], 0],
		"block": ["ffffff", "ffffff", [0, 0, 0, 0], 0, [16, 12]],
		"dark": ["f1f2f3", "111111", [0, 6, 0, 0], 0],
		"button": ["ffffff", "111111", [2, 2, 2, 2], 0, [13, 4]],
		"button_hover": ["d3d8dc", "111111", [2, 2, 2, 2], 0, [13, 4]],
		"button_down": ["111111", "111111", [2, 2, 2, 2], 0, [13, 4]],
		"button_off": ["e4e6e8", "a9aeb3", [2, 2, 2, 2], 0, [13, 4]],
		"field": ["ffffff", "111111", [2, 2, 2, 2], 0],
		"field_focus": ["ffffff", "1746a2", [3, 3, 3, 3], 0],
		"primary": ["111111", "111111", [2, 2, 2, 2], 0, [15, 5]],
		"primary_hover": ["3a3a3a", "3a3a3a", [2, 2, 2, 2], 0, [15, 5]],
		"seal": ["111111", "111111", [2, 2, 2, 2], 0, [15, 5]],
		"seal_hover": ["3a3a3a", "3a3a3a", [2, 2, 2, 2], 0, [15, 5]],
		"alarm": ["c4001f", "c4001f", [0, 0, 0, 0], 0],
		"dark_button": ["ffffff", "111111", [2, 2, 2, 2], 0, [13, 6]],
		"dark_hover": ["d3d8dc", "111111", [2, 2, 2, 2], 0, [13, 6]],
		"band": ["f1f2f3", "111111", [0, 0, 0, 6], 0],
		"rail": ["111111", "111111", [0, 0, 0, 0], 0, [0, 0]],
		"drawer": ["f1f2f3", "111111", [0, 0, 0, 0], 0],
	},
	"d": {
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
		"rail": ["17130f", "17130f", [0, 0, 0, 0], 0, [0, 0]],
		"drawer": ["231d18", "231d18", [0, 0, 0, 0], 0],
	},
}

const FORMS := {
	"": {"section": 0.0, "bars": "track", "bar": 0, "across": 1.0, "medal": "seal", "grid": 0.0, "head": 0.0, "faces": "8a8877", "link": 0, "stat": 0.0},
	"a": {"section": 2.0, "bars": "scale", "bar": 11, "across": 1.0, "medal": "edge", "grid": 1.0, "head": 0.0, "faces": "cfd5db", "link": 0, "stat": 124.0},
	"b": {"section": 0.0, "bars": "solid", "bar": 9, "across": 0.92, "medal": "tab", "grid": 0.0, "head": 0.0, "faces": "565656", "link": 1, "stat": 102.0},
	"c": {"section": 5.0, "bars": "units", "bar": 15, "across": 1.03, "medal": "domain", "grid": 0.0, "head": 62.0, "faces": "c3c8cc", "link": 0, "stat": 125.0},
	"d": {"section": 3.0, "bars": "ticks", "bar": 13, "across": 1.0, "medal": "domain", "grid": 0.0, "head": 0.0, "faces": "463b2f", "scales": [0.75, 0.83334, 1.0], "usual": 1, "link": 1, "stat": 118.0},
}

const SERIES := {
	"": ["284f6b", "a8701a", "3f6b36", "9e3524", "6b4f86"],
	"a": ["17408b", "d9661f", "0d8a72", "b3062b", "7a4bb0"],
	"b": ["ffffff", "ffb35c", "63d293", "ff8375", "9db8ff"],
	"c": ["1746a2", "f08a00", "007c74", "c4001f", "111111"],
	"d": ["f1e7d3", "e2a22b", "5db9a0", "628cd2", "c27298"],
}

const STEPS := {
	"": ["5f828d", "284f6b", "875c0c"],
	"a": ["a9c0e4", "5480c4", "17408b"],
	"b": ["6b6b6b", "a6a6a6", "f5f5f5"],
	"c": ["7cc4be", "007c74", "111111"],
	"d": ["4a9682", "7fd0ba", "f1e7d3"],
}

const RAMPS := {
	"": {
		"cool": ["ece7d3", "c6d0b2", "8db49f", "519091", "2f667f", "1f3a56"],
		"hot": ["ece7d3", "e6c98a", "d59349", "b9502f", "7a2327", "3f1220"],
		"warm": ["2c5f8a", "7fb0c4", "dfe3cf", "e8c57a", "d2783f", "8c2a26"],
		"split": ["9c3322", "cf7f5c", "ead2b8", "e9e8df", "b4cad0", "6d9db3", "2c6184"],
		"war": ["c98a72", "dcd8c4", "8fb1c2"],
	},
	"a": {
		"cool": ["f3f6fa", "cddcef", "9dbbe0", "658fcb", "3463ab", "12326f"],
		"hot": ["f8f4f5", "f3cdd2", "e79aa6", "d25c72", "ab2747", "690a28"],
		"warm": ["2b5fb0", "8fb4dd", "eef1f4", "f3b79a", "dc6b47", "991d2c"],
		"split": ["a81f36", "de7d83", "f3cfd0", "f2f4f6", "c5d6ee", "7ba0d6", "2650a0"],
		"war": ["de7d83", "eef1f4", "7ba0d6"],
	},
	"b": {
		"cool": ["2e2e2e", "2f4c66", "2f6f9e", "3897cf", "69c0f0", "d2efff"],
		"hot": ["2e2e2e", "5e3030", "953a36", "cf4f43", "ff8361", "ffd2ae"],
		"warm": ["3d8fe0", "5a7fa8", "4a4a4a", "a8704e", "ef7f43", "ffc09a"],
		"split": ["ff6a58", "b85047", "6b4240", "444444", "3d5c70", "3f8dbb", "6fd0ff"],
		"war": ["d8584b", "444444", "4a9ad0"],
	},
	"c": {
		"cool": ["ffffff", "c6d3ec", "8aa5d8", "4d74c0", "1746a2", "0b2458"],
		"hot": ["ffffff", "ffd0c4", "ff9a86", "ee5545", "c4001f", "5e000f"],
		"warm": ["1746a2", "7d9bd4", "ffffff", "ffcf9e", "f08a00", "c4001f"],
		"split": ["c4001f", "ee6a5d", "fbc9c1", "ffffff", "c6d3ec", "6d8fce", "1746a2"],
		"war": ["ee6a5d", "ffffff", "6d8fce"],
	},
	"d": {
		"cool": ["34343a", "33506b", "3f73a3", "5f9bcf", "9cc6ea", "e6f1f7"],
		"hot": ["3a3230", "6d3529", "a8432c", "de5f3a", "f79a6b", "fde0c0"],
		"warm": ["4f8fd8", "4d6f97", "4a4643", "9a6236", "de8a35", "fbd08a"],
		"split": ["f2603f", "a94f3a", "664037", "45413d", "3f5f57", "489682", "7fe0c4"],
		"war": ["d8583e", "45413d", "4f8fd8"],
	},
}

const MAPS := {
	"a": {
		"glyphs": "glyphs_a", "glyph_rows": 1168, "land": "ffffff", "border": "3d4650", "within": "6d7680", "coast": "5b7387", "mark": "17408b",
		"fill": 0.72, "band": 0.95, "hills": 0.42, "border_width": 1.0, "within_width": 0.45, "coast_width": 0.6, "shelf": 1.0, "loose": 0.22, "swell": 1.3, "river": 0.9, "halo": 0.0,
	},
	"b": {
		"glyphs": "glyphs_b", "glyph_rows": 1004, "land": "3a3a3a", "border": "0c0c0c", "within": "0c0c0c", "coast": "0c0c0c", "mark": "ffffff",
		"fill": 1.0, "band": 0.0, "hills": 0.5, "border_width": 1.5, "within_width": 0.5, "coast_width": 0.0, "shelf": 0.0, "loose": 0.14, "swell": 1.35, "river": 0.35, "halo": 0.32,
	},
	"c": {
		"glyphs": "glyphs_c", "glyph_rows": 1220, "land": "ffffff", "border": "ffffff", "within": "ffffff", "coast": "ffffff", "mark": "111111",
		"fill": 1.0, "band": 0.0, "hills": 0.0, "border_width": 2.6, "within_width": 0.45, "coast_width": 0.0, "shelf": 0.0, "loose": 0.08, "swell": 1.35, "river": 0.45, "halo": 0.0,
	},
	"d": {
		"glyphs": "glyphs_d", "glyph_rows": 1168, "land": "463b2f", "border": "f1e7d3", "within": "17130f", "coast": "f1e7d3", "mark": "f1e7d3",
		"fill": 1.0, "band": 0.0, "hills": 0.0, "border_width": 1.0, "within_width": 0.5, "coast_width": 1.0, "shelf": 0.0, "loose": 0.04, "swell": 1.0, "most": 32.0, "lanes": 0.0, "lakes": 0.0, "river": 0.3, "halo": 0.0, "regions": 235.0,
		"inks": ["7e4238", "7d583a", "605f3c", "47593f", "4a5865", "5f4356", "365953"], "mine": ["a23c2b", "965624", "6c6724", "3f7038", "3b6590", "84406f", "1d7067"],
	},
}

const DOMAINS := {
	"state": ["1746a2", "ffffff"],
	"economy": ["6cc1e8", "111111"],
	"society": ["007c74", "ffffff"],
	"world": ["8a1f5c", "ffffff"],
	"record": ["111111", "ffffff"],
}

const INKS := {"state": "f1e7d3", "economy": "e2a22b", "society": "5db9a0", "world": "628cd2", "force": "c27298", "record": "c0b6a6"}

const ROOMS := {
	"cabinet": "state", "law": "state", "powers": "state", "people": "society", "tools": "state", "minds": "state",
	"economy": "economy", "exchange": "economy", "budget": "economy", "interest": "economy",
	"society": "society", "tech": "society", "climate": "society", "region": "society",
	"foreign": "world", "military": "world", "intel": "world", "country": "world", "orgs": "world",
	"press": "record", "chronicle": "record",
}

static func kept() -> String:
	var cfg := ConfigFile.new()
	cfg.load("user://settings.cfg")
	var name: Variant = cfg.get_value("ui", "look", "classic")
	return name if name is String and KEPT.has(name) else "classic"

static func keep(name: String) -> void:
	var cfg := ConfigFile.new()
	cfg.load("user://settings.cfg")
	cfg.set_value("ui", "look", name)
	cfg.save("user://settings.cfg")

static func chosen() -> String:
	if not OS.has_environment("NI_LOOK"):
		return KEPT[kept()]
	var asked := OS.get_environment("NI_LOOK")
	return asked if TONES.has(asked) else ""
