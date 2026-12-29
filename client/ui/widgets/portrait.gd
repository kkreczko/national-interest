class_name Portrait
extends Control

const DIR := "res://assets/people/"
const CAST := "res://assets/cast/"
const COUNT := {
	"euro": {"m": 44, "f": 26, "mil": 6, "cle": 4}, "mena": {"m": 24, "f": 14, "mil": 6, "cle": 4, "trad": 8, "scarf": 10}, "africa": {"m": 26, "f": 16, "mil": 6, "cle": 4},
	"sasia": {"m": 22, "f": 12, "mil": 6, "cle": 4, "scarf": 5}, "easia": {"m": 26, "f": 16, "mil": 6, "cle": 4}, "seasia": {"m": 20, "f": 12, "mil": 6, "cle": 4, "scarf": 5}, "latin": {"m": 24, "f": 14, "mil": 6, "cle": 4},
}
const MIX := {
	"USA": {"euro": 64, "africa": 14, "latin": 16, "easia": 4, "sasia": 2}, "CAN": {"euro": 78, "easia": 10, "sasia": 8, "africa": 4}, "GBR": {"euro": 86, "sasia": 9, "africa": 5}, "FRA": {"euro": 86, "mena": 9, "africa": 5},
	"BRA": {"latin": 45, "euro": 33, "africa": 22}, "ARG": {"euro": 60, "latin": 40}, "URY": {"euro": 70, "latin": 30}, "CHL": {"latin": 65, "euro": 35}, "CUB": {"latin": 60, "africa": 40}, "DOM": {"latin": 60, "africa": 40}, "COL": {"latin": 85, "africa": 15},
	"ZAF": {"africa": 82, "euro": 13, "sasia": 5}, "RUS": {"euro": 90, "easia": 5, "mena": 5}, "KAZ": {"easia": 65, "euro": 30, "mena": 5}, "KGZ": {"easia": 80, "euro": 20}, "UZB": {"mena": 60, "easia": 40}, "TKM": {"mena": 60, "easia": 40}, "TJK": {"mena": 100},
	"ISR": {"euro": 50, "mena": 50}, "GEO": {"euro": 75, "mena": 25}, "ARM": {"mena": 65, "euro": 35}, "AZE": {"mena": 90, "euro": 10}, "TUR": {"mena": 70, "euro": 30}, "CYP": {"euro": 60, "mena": 40}, "ALB": {"euro": 100}, "MYS": {"seasia": 72, "easia": 21, "sasia": 7}, "SGP": {"easia": 78, "seasia": 13, "sasia": 9},
	"AUS": {"euro": 85, "easia": 9, "sasia": 6}, "NZL": {"euro": 78, "seasia": 22}, "AFG": {"mena": 70, "sasia": 20, "easia": 10}, "PAK": {"sasia": 80, "mena": 20}, "SDN": {"africa": 80, "mena": 20}, "MRT": {"mena": 60, "africa": 40}, "TCD": {"africa": 100},
	"SUR": {"africa": 45, "sasia": 35, "latin": 20}, "GUY": {"sasia": 45, "africa": 40, "latin": 15}, "TTO": {"sasia": 45, "africa": 45, "latin": 10}, "MUS": {"sasia": 70, "africa": 30}, "MDG": {"africa": 60, "seasia": 40},
}
const MENA := "ARE BHR IRN IRQ JOR KWT LBN OMN PSE QAT SAU SYR YEM DZA EGY LBY MAR TUN"
const EAST := "CHN JPN KOR PRK TWN MNG"
const SOUTH := "BGD BTN IND LKA MDV NPL"
const SEAST := "BRN IDN KHM LAO MMR PHL THA TLS VNM"
const CARIB := "ATG BHS BLZ BRB DMA GRD HTI JAM KNA LCA VCT"
const GULF := {"SAU": 0.95, "ARE": 0.9, "QAT": 0.9, "KWT": 0.85, "BHR": 0.7, "OMN": 0.4, "YEM": 0.3, "JOR": 0.15, "IRQ": 0.15}
const VEIL := {"IRN": 1.0, "AFG": 1.0, "SAU": 0.95, "YEM": 0.95, "QAT": 0.8, "KWT": 0.7, "ARE": 0.75, "BHR": 0.7, "OMN": 0.8, "EGY": 0.65, "LBY": 0.75, "IRQ": 0.7, "SDN": 0.0, "JOR": 0.6, "SYR": 0.5, "PSE": 0.65, "DZA": 0.45, "MAR": 0.45, "TUN": 0.25, "TUR": 0.3, "PAK": 0.7, "BGD": 0.4, "MDV": 0.7, "IDN": 0.6, "MYS": 0.6, "BRN": 0.8}
var _image: Texture2D
var _ground := Color(Look.form.faces) if Look.plain else Color("7b867c")
var _flip := false

static func of(p: Dictionary, side := 64) -> Portrait:
	var w := Portrait.new()
	var seed := int(p.get("face", 0))
	var iso := "POL"
	if p.get("country") != null and Game.defs.has("countries"):
		var d: Dictionary = Game.defs.countries[int(p.country)]
		iso = str(d.iso3)
		w._ground = Color(str(d.color)).lerp(Color(Look.form.faces), 1.0 if Look.plain else 0.62).darkened(0.0 if Look.plain else 0.12)
	w._image = pick(seed, bool(p.get("female", false)), int(p.get("age", 50)), iso, str(p.get("role", "")))
	w._flip = (seed / 7) % 2 == 1
	w.custom_minimum_size = Vector2(side, side * 1.25)
	w.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	w.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	w.clip_contents = true
	return w

static func sign(p: Dictionary, side := 40.0, colour: Variant = null, office := "", ring: Variant = null) -> FaceSign:
	return FaceSign.of(p, side, colour, office, ring)

static func home(p: Dictionary) -> String:
	if p.get("country") != null and Game.defs.has("countries"):
		return str(Game.defs.countries[int(p.country)].iso3)
	return "POL"

static func group_of(iso: String, r: RandomNumberGenerator) -> String:
	if MIX.has(iso):
		var n := r.randf() * 100.0
		for g in MIX[iso]:
			n -= MIX[iso][g]
			if n < 0:
				return g
		return MIX[iso].keys()[0]
	if iso in MENA:
		return "mena"
	if iso in EAST:
		return "easia"
	if iso in SOUTH:
		return "sasia"
	if iso in SEAST:
		return "seasia"
	if iso in CARIB:
		return "africa"
	for d in Game.defs.countries:
		if d.iso3 == iso:
			return {"Africa": "africa", "Asia": "easia", "Europe": "euro", "Oceania": "seasia"}.get(str(d.continent), "latin")
	return "euro"

static func pick(seed: int, female: bool, age: int, iso: String, role: String, dir := DIR) -> Texture2D:
	var r := RandomNumberGenerator.new()
	r.seed = hash(seed * 7919 + 13)
	var g := group_of(iso, r)
	var habit := r.randf()
	var kind := "f" if female else "m"
	if female:
		if COUNT[g].has("scarf") and habit < VEIL.get(iso, 0.0):
			kind = "scarf"
	elif role == "officer":
		kind = "mil"
	elif role == "cleric":
		kind = "cle"
	elif g == "mena" and habit < GULF.get(iso, 0.0):
		kind = "trad"
	var n := r.randi() % int(COUNT[g][kind])
	var stage := 0 if age < 47 else (1 if age < 63 else 2)
	if kind == "mil":
		stage = maxi(stage, 1)
	var cast := CAST if dir == DIR else CAST + "signs/"
	for tries in [[kind, n, stage], [kind, n, 1], ["f" if female else "m", n % int(COUNT[g]["f" if female else "m"]), 1]]:
		var name := "%s_%s%02d_%d.webp" % [g, tries[0], tries[1], tries[2]]
		if Look.look == "d" and ResourceLoader.exists(cast + name):
			return load(cast + name)
		if ResourceLoader.exists(dir + name):
			return load(dir + name)
	return null

func _draw() -> void:
	var s := Vector2(minf(size.x, size.y / 1.25), minf(size.y, size.x * 1.25))
	var o := (size - s) / 2.0
	var all := Rect2(Vector2.ZERO, s)
	draw_set_transform(o)
	draw_rect(all, _ground)
	if not Look.plain:
		draw_rect(Rect2(0, s.y * 0.5, s.x, s.y * 0.5), Color(_ground.darkened(0.22), 0.5))
	if _image:
		var part := Rect2(0, 0, _image.get_width(), _image.get_height())
		if s.x < 56:
			part = Rect2(part.size.x * 0.13, part.size.y * 0.02, part.size.x * 0.74, part.size.y * 0.74)
		if _flip:
			draw_set_transform(o + Vector2(s.x, 0), 0, Vector2(-1, 1))
		draw_texture_rect_region(_image, all, part)
		draw_set_transform(o)
	if Look.plain:
		return
	draw_rect(all.grow(-0.75), Look.TEXT, false, 1.5)
	if s.x >= 56:
		draw_rect(all.grow(-3.5), Color(Look.BRASS, 0.85), false, 1.0)
	draw_set_transform(Vector2.ZERO)
