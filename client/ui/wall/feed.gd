class_name Feed
extends Node

const NEWS := 12
const GROUPS := ["neighbours", "largest"]
var kept := {}
var told := {}
var courses := {}
var start := 0
var events: Array = []
var ours: Array = []
var asked := {}
var near: Array = []
var _serial := 0

func get_data(method: String, params := {}) -> Variant:
	var now := _serial
	var q := params.duplicate()
	if not q.has("country"):
		q.country = Game.me()
	var r: Dictionary = await Net.ask(method, q)
	return r.result if r.ok and is_inside_tree() and now == _serial else null

func gather(tiles: Array) -> bool:
	_serial += 1
	var now := _serial
	var of := func(kind: String) -> Array: return tiles.filter(func(t: Dictionary) -> bool: return t.kind == kind)
	var figures: Array = of.call("figure")
	var series: Array = of.call("series")
	if not figures.is_empty():
		var list: Variant = await get_data("office.figures")
		if now != _serial:
			return false
		kept = {}
		for f: Dictionary in list if list != null else []:
			kept[str(f.id)] = f
		var topics := {}
		for t: Dictionary in figures:
			if kept.has(str(t.topic)) and own(t):
				topics[str(t.topic)] = true
		told = {}
		if not topics.is_empty():
			var got: Variant = await get_data("office.series", {"topics": topics.keys()})
			if now != _serial:
				return false
			if got != null:
				for k: String in topics:
					told[k] = OfficePage._told(kept[k], got)
	if not series.is_empty():
		if series.any(func(t: Dictionary) -> bool: return t.get("group", "") == "neighbours"):
			var d: Variant = await get_data("nations.borders")
			if now != _serial:
				return false
			near = [] if d == null else d.neighbours.map(func(n: Dictionary) -> int: return int(n.country)).filter(func(i: int) -> bool: return i != Game.me() and Game.alive(i))
		var few := {}
		var many := {}
		var ids := {Game.me(): true}
		for t: Dictionary in series:
			(many if t.get("shape", "lines") == "ranking" else few)[str(t.figure)] = true
			for c: int in states(t):
				ids[c] = true
		courses = {}
		for x: Array in [[few, ids.keys()], [many, Published.states()]]:
			if x[0].is_empty():
				continue
			var got := await Published.read(self, x[1], x[0].keys())
			if now != _serial:
				return false
			if got.is_empty():
				continue
			start = got.start
			for k: String in x[0]:
				var by := {}
				for id: int in got.series:
					var v := Published.values(got.series[id], k)
					if v.size() > 0:
						by[id] = v
				courses["%s/%s" % [k, "all" if x[0] == many else "few"]] = by
	var news: Array = of.call("news")
	if not news.is_empty():
		for mine: bool in [true, false]:
			if news.any(func(t: Dictionary) -> bool: return bool(t.get("own", true)) == mine):
				var list: Variant = await get_data("world.events", {"since": Game.date() - NEWS, "min": 0.0 if mine else 35.0, "country": Game.me() if mine else null, "joined": true})
				if now != _serial:
					return false
				if mine:
					ours = list if list != null else []
				else:
					events = list if list != null else []
	var one: Array = of.call("event")
	asked = {}
	if not one.is_empty():
		var list: Variant = await get_data("world.events", {"ids": one.map(func(t: Dictionary) -> int: return int(t.event))})
		if now != _serial:
			return false
		for e: Dictionary in list if list != null else []:
			asked[int(e.id)] = e
	return true

static func own(t: Dictionary) -> bool:
	var who := str(t.get("subject", ""))
	return who == "" or who == "country:%d" % Game.me()

func states(t: Dictionary) -> Array:
	var out: Array = []
	match str(t.get("group", "")):
		"neighbours": out = near.slice(0, BesidePage.MOST)
		"largest": out = Published.largest().slice(0, BesidePage.MOST)
		_:
			for iso: String in t.get("states", []):
				var c: int = Game.defs.countries.find_custom(func(x: Dictionary) -> bool: return x.iso3 == iso)
				if c >= 0 and c != Game.me() and Game.alive(c):
					out.append(c)
	return out
