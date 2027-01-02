class_name Finder
extends Control

const WIDE := 640.0
const SHOWN := 9
const KINDS := ["page", "action", "country", "figure", "person", "firm", "party", "media", "law"]
const WAIT := 0.18
static var _last := ""
var right := 0.0
var _field := LineEdit.new()
var _rows := Kit.col(2)
var _box := PanelContainer.new()
var _all: Array = []
var _found: Array = []
var _named: Array = []
var _at := 0
var _serial := 0

class Row extends Button:
	var title := ""
	var under := ""
	var kind := ""
	var on := false

	func _init() -> void:
		focus_mode = Control.FOCUS_NONE
		mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
		custom_minimum_size.y = 50.0
		size_flags_horizontal = Control.SIZE_EXPAND_FILL
		for st in ["normal", "hover", "pressed"]:
			add_theme_stylebox_override(st, Look.empty())

	func _draw() -> void:
		if on or is_hovered():
			draw_rect(Rect2(Vector2.ZERO, size), Look.CARD)
		if on:
			draw_rect(Rect2(0, 0, 4, size.y), Look.TEXT)
		var side := Look.ui.get_string_size(kind, HORIZONTAL_ALIGNMENT_LEFT, -1, 13).x
		draw_string(Look.ui, Vector2(size.x - side - 14.0, 21.0), kind, HORIZONTAL_ALIGNMENT_LEFT, -1, 13, Look.TEXT_DIM)
		draw_string(Look.ui_bold, Vector2(16, 21.0), title, HORIZONTAL_ALIGNMENT_LEFT, size.x - side - 46.0, 16, Look.TEXT)
		draw_string(Look.ui, Vector2(16, 40.0), under, HORIZONTAL_ALIGNMENT_LEFT, size.x - 32.0, 13, Look.TEXT_DIM)

func _ready() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	var s := Look.box(Look.SHEET, Look.TEXT, 0, 14)
	_box.add_theme_stylebox_override("panel", s)
	_box.add_to_group(Toasts.SOLID)
	add_child(_box)
	_field.placeholder_text = Kit.t("find.hint")
	_field.clear_button_enabled = true
	_field.text = _last
	_field.add_theme_font_size_override("font_size", 18)
	_field.text_changed.connect(_search)
	_field.gui_input.connect(_key)
	var c := Kit.col(8)
	c.add_child(Cards.skip(_field))
	c.add_child(_rows)
	_box.add_child(c)
	_lay()
	resized.connect(_lay)
	_field.grab_focus.call_deferred()
	_field.select_all.call_deferred()
	_search(_last)
	_all = await _gather()
	if is_inside_tree():
		_search(_field.text)

func _lay() -> void:
	var wide := minf(WIDE, size.x - 40.0)
	_box.custom_minimum_size.x = wide
	_box.reset_size()
	_box.position = Vector2(maxf(20.0, minf(right, size.x - 20.0) - wide), Strip.TALL + 6.0)

func _gui_input(e: InputEvent) -> void:
	if e is InputEventMouseButton and e.pressed:
		close()

func close() -> void:
	queue_free()

func _key(e: InputEvent) -> void:
	if not e is InputEventKey or not e.pressed:
		return
	match e.keycode:
		KEY_DOWN: _mark(_at + 1)
		KEY_UP: _mark(_at - 1)
		KEY_ENTER, KEY_KP_ENTER: _take(_at)
		KEY_ESCAPE: close()
		_: return
	_field.accept_event()

func _mark(i: int) -> void:
	if _found.is_empty():
		return
	_at = wrapi(i, 0, _found.size())
	for k in _rows.get_child_count():
		var r := _rows.get_child(k)
		if r is Row:
			r.on = k == _at
			r.queue_redraw()

func _take(i: int) -> void:
	if i < 0 or i >= _found.size():
		return
	var x: Dictionary = _found[i]
	_last = _field.text
	close()
	x.go.call()

static func both(key: String) -> Array:
	return ["pl", "en"].map(func(l: String) -> String: return I18n.in_lang(l, key))

static func entry(kind: String, names: Array, under: String, go: Callable, words := "") -> Dictionary:
	return {"kind": kind, "title": Poster.capital(RichCard.plain(str(names[0 if I18n.lang == "pl" else names.size() - 1]))), "keys": names.map(func(n: String) -> String: return CompendiumPage._fold(n)), "under": under, "words": CompendiumPage._fold(words), "go": go}

static func pages() -> Array:
	var out: Array = []
	for d: Dictionary in Book.DOMAINS:
		for a: Dictionary in d.areas:
			if a.tabs.is_empty():
				out.append(entry("page", both("shell.area." + a.id), Kit.t("shell.domain." + d.id), func() -> void: Game.open_panel.emit(a.of, {})))
			var open := Book.open_tabs(a.of)
			for t: String in a.tabs:
				if t in open:
					out.append(entry("page", both("tab." + t), Book.place("%s/%s" % [a.of, t], false), func() -> void: Game.open_panel.emit(a.of, {"tab": t}), " ".join(both("shell.area." + a.id))))
	return out

static func order(x: Dictionary) -> Dictionary:
	var page := str(x.get("page", ""))
	var where := Book.place(page) if page != "" else ""
	var shut: Variant = x.get("blocked")
	var go := func() -> void:
		if not Book.find(page.get_slice("/", 0), page.get_slice("/", 1)).is_empty():
			Way.to({"page": page})
		if shut == null:
			Way.go(x)
	return entry("action", both("action." + str(x.order.get("action", x.id))), where if shut == null else "%s · %s" % [where, I18n.error(str(shut))], go, str(x.get("text", "")))

func _gather() -> Array:
	var out := pages()
	var got: Array = await Way.actions() if Game.mode() == "play" else [false, []]
	for x: Dictionary in got[1]:
		out.append(order(x))
	for i in Game.defs.countries.size():
		var c: Dictionary = Game.defs.countries[i]
		out.append(entry("country", [str(c.name.pl), str(c.name.en)], Kit.t("find.country"), func() -> void: Game.select("country:%d" % i)))
	var told := {}
	for l: String in ["pl", "en"]:
		var r: Dictionary = await Net.ask("guide.index", {"lang": l, "country": Game.me()})
		if not r.ok:
			continue
		for x: Dictionary in r.result.entries:
			if str(x.kind) in ["action", "law"]:
				continue
			if not told.has(x.id):
				told[x.id] = {}
			told[x.id][l] = x
	var named := {}
	for id: String in told:
		var x: Dictionary = told[id].get(I18n.lang, told[id].values()[0])
		if not named.has(x.name) or str(x.kind) == "policy":
			named[x.name] = id
	for id: String in named.values():
		var x: Dictionary = told[id].get(I18n.lang, told[id].values()[0])
		out.append(entry("figure", ["pl", "en"].map(func(l: String) -> String: return str(told[id].get(l, x).name)), Poster.capital(str(x.family) if str(x.family) != "" else Kit.t("guide.kind.one." + str(x.kind))), func() -> void: Game.open_panel.emit("guide", {"tab": "compendium", "entry": id}), CompendiumPage._marks.sub(str(x.about), "$1", true)))
	var laws: Dictionary = await Net.ask("politics.laws", {"country": Game.me()})
	if laws.ok:
		for x: Dictionary in laws.result:
			out.append(entry("law", [str(x.title)], Kit.t("tab.laws"), func() -> void: Game.open_panel.emit("law", {"tab": "laws", "law": int(x.id)}), " ".join(x.changes.map(func(c: Variant) -> String: return str(c)))))
	return out

static func score(x: Dictionary, words: PackedStringArray) -> float:
	var best := INF
	for i in x.keys.size():
		var k := str(x.keys[i])
		if not CompendiumPage._has(k, words):
			continue
		var whole := " ".join(words)
		var n := 0.0 if k == whole else 1.0 if k.begins_with(whole) else 2.0 if words.size() > 0 and (" " + k).contains(" " + words[0]) else 3.0
		best = minf(best, n + k.length() * 0.002)
	if best == INF and CompendiumPage._has(" ".join(x.keys) + " " + str(x.words), words):
		best = 6.0
	return best + KINDS.find(x.kind) * 0.1

static func sift(all: Array, text: String) -> Array:
	var words := CompendiumPage._fold(text).split(" ", false)
	if words.is_empty():
		return []
	var out: Array = []
	for x: Dictionary in all:
		var n := score(x, words)
		if n < INF:
			out.append([n, x])
	out.sort_custom(func(a: Array, b: Array) -> bool: return a[0] < b[0])
	return out.map(func(a: Array) -> Dictionary: return a[1])

func _search(text: String) -> void:
	_serial += 1
	var now := _serial
	_named = []
	_draw_rows(text)
	if text.strip_edges().length() < 3:
		return
	await get_tree().create_timer(WAIT).timeout
	if now != _serial or not is_inside_tree():
		return
	var r: Dictionary = await Net.ask("world.search", {"kinds": ["person", "firm", "party", "media"], "search": text.strip_edges()})
	if now != _serial or not is_inside_tree() or not r.ok:
		return
	for x: Dictionary in r.result.slice(0, 20):
		var id := str(x.id)
		_named.append(entry(id.get_slice(":", 0), [str(x.name)], Game.country_name(int(x.country)) if x.country != null else "", func() -> void: Game.open_panel.emit("entity", {"id": id})))
	_draw_rows(text)

func _draw_rows(text: String) -> void:
	_found = sift(_all + _named, text).slice(0, SHOWN)
	Kit.clear(_rows)
	_at = 0
	for i in _found.size():
		var x: Dictionary = _found[i]
		var r := Row.new()
		r.title = x.title
		r.under = x.under
		r.kind = Kit.t("find.kind." + str(x.kind))
		r.on = i == 0
		r.pressed.connect(_take.bind(i))
		_rows.add_child(Cards.skip(r))
	if _found.is_empty():
		_rows.add_child(Cards.skip(Kit.para(Kit.t("find.none" if text.strip_edges() != "" and not _all.is_empty() else "find.about"), 14, Look.TEXT_DIM)))
	_lay.call_deferred()
