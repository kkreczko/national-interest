class_name Walls
extends Node

signal changed
signal added(id: int)
const FILE := "res://ui/wall/ready.json"
const SIZES := {"figure": [3, 2], "series": [6, 5], "page": [6, 6], "map": [6, 6], "news": [4, 6], "event": [4, 2], "entity": [4, 4]}
static var _now := 0
static var _whose := ""
static var _ready_made := {}
var list: Array = []

static func made() -> Dictionary:
	if _ready_made.is_empty():
		_ready_made = JSON.parse_string(FileAccess.get_file_as_string(FILE))
	return _ready_made

static func title(w: Dictionary) -> String:
	return str(w.name) if str(w.get("name", "")) != "" else Kit.t("wall.ready." + str(w.made)) if w.has("made") else Kit.t("wall.unnamed")

func read() -> void:
	var r: Dictionary = await Net.ask("wall.read")
	if not is_inside_tree():
		return
	list = r.result if r.ok else []
	var whose := "%s/%s" % [Game.status.get("meta", {}).get("born", ""), Game.country()]
	if whose != _whose:
		_whose = whose
		_now = 0
	changed.emit()

func keep() -> void:
	var r: Dictionary = await Net.ask("wall.keep", {"walls": list})
	if not r.ok:
		Game.notice.emit(I18n.error(r.error), true)

func at() -> int:
	return clampi(_now, 0, maxi(list.size() - 1, 0))

func wall() -> Dictionary:
	return list[at()] if not list.is_empty() else {}

func tiles() -> Array:
	return wall().get("tiles", [])

func turn(i: int) -> void:
	_now = i
	changed.emit()

func start(name := "") -> void:
	list.append({"name": name, "tiles": []})
	turn(list.size() - 1)
	keep()

func take(made_id: String) -> void:
	var from: Dictionary = made().ready.filter(func(x: Dictionary) -> bool: return x.id == made_id)[0]
	var w := {"name": "", "made": made_id, "tiles": from.tiles.duplicate(true)}
	for i in w.tiles.size():
		w.tiles[i].id = i + 1
	if tiles().is_empty() and not list.is_empty():
		if str(wall().get("name", "")) != "":
			w.name = wall().name
		list[at()] = w
		changed.emit()
	else:
		list.append(w)
		turn(list.size() - 1)
	keep()

func rename(name: String) -> void:
	wall().name = name.strip_edges()
	changed.emit()
	keep()

func drop() -> void:
	if list.is_empty():
		return
	list.remove_at(at())
	turn(maxi(at() - 1, 0))
	keep()

static func same(a: Dictionary, b: Dictionary) -> bool:
	var bare := func(t: Dictionary) -> String:
		var out := t.duplicate(true)
		for k: String in ["id", "at", "size", "name", "called", "from"]:
			out.erase(k)
		return JSON.stringify(JSON.parse_string(JSON.stringify(out)), "", true)
	return bare.call(a) == bare.call(b)

func pin(spec: Dictionary) -> void:
	if list.is_empty():
		list.append({"name": "", "tiles": []})
	if tiles().any(func(t: Dictionary) -> bool: return same(t, spec)):
		Game.notice.emit(Kit.t("wall.pinned.already", {"name": title(wall())}), false)
		return
	Game.notice.emit(Kit.t("wall.pinned", {"name": title(wall())}), false)
	var t := spec.duplicate(true)
	var size: Array = t.get("size", SIZES.get(t.kind, [6, 4]))
	t.erase("size")
	t.id = tiles().reduce(func(n: int, x: Dictionary) -> int: return maxi(n, int(x.id)), 0) + 1
	t.at = {}
	var widths := {}
	for x: Dictionary in tiles():
		for k: String in x.get("at", {}):
			widths[k] = true
	if widths.is_empty():
		widths[str(Pack.WIDE)] = true
	for k: String in widths:
		var cols := int(k)
		var r := Pack.room(Pack.lay(tiles(), cols), Vector2i(mini(int(size[0]), cols), int(size[1])), cols)
		t.at[k] = [r.position.x, r.position.y, r.size.x, r.size.y]
	tiles().append(t)
	changed.emit()
	added.emit(t.id)
	keep()

func remove(id: int) -> void:
	wall().tiles = tiles().filter(func(t: Dictionary) -> bool: return int(t.id) != id)
	changed.emit()
	keep()

func move(id: int, to: int) -> void:
	var t: Array = tiles().filter(func(x: Dictionary) -> bool: return int(x.id) == id)
	if t.is_empty() or to == at():
		return
	if list[to].tiles.any(func(x: Dictionary) -> bool: return same(x, t[0])):
		Game.notice.emit(Kit.t("wall.pinned.already", {"name": title(list[to])}), false)
		changed.emit()
		return
	var size: Array = t[0].at.values()[0]
	remove(id)
	var back := at()
	_now = to
	var spec: Dictionary = t[0].duplicate(true)
	spec.size = [int(size[2]), int(size[3])]
	pin(spec)
	turn(back)

func place(places: Dictionary, cols: int) -> void:
	for t: Dictionary in tiles():
		if places.has(int(t.id)):
			var r: Rect2i = places[int(t.id)]
			t.get_or_add("at", {})[str(cols)] = [r.position.x, r.position.y, r.size.x, r.size.y]
	keep()
