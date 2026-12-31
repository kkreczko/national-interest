extends Node

const Watch := preload("res://dev/watch.gd")
var _wrong := 0

func _ready() -> void:
	Watch.start()
	get_window().size = Vector2i(3440, 1440)
	add_child(load("res://ui/ui.tscn").instantiate())
	Game.defs_ready.connect(_run)
	Net.start_local()

func _say(what: String, ok: bool, seen: Variant = "") -> void:
	print("ok    " if ok else "WRONG ", what, "" if ok else "  " + str(seen))
	if not ok:
		_wrong += 1

func _frames(n := 4) -> void:
	for i in n:
		await get_tree().process_frame

func _hud() -> Shell:
	return get_child(0).hud

func _clean(places: Dictionary, cols: int) -> bool:
	for a: int in places:
		if places[a].position.x < 0 or places[a].end.x > cols or places[a].position.y < 0:
			return false
		for b: int in places:
			if a < b and places[a].intersects(places[b]):
				return false
	return true

func _layout() -> void:
	var draw := RandomNumberGenerator.new()
	draw.seed = 5
	var bad := 0
	for turn in 300:
		var tiles: Array = []
		for i in 30:
			tiles.append({"id": i + 1, "kind": "figure", "at": {"24": [draw.randi_range(0, 18), draw.randi_range(0, 30), draw.randi_range(2, 6), draw.randi_range(1, 7)]}})
		for cols: int in [6, 12, 18, 24]:
			var places := Pack.lay(tiles, cols)
			if places.size() != 30 or not _clean(places, cols):
				bad += 1
			var id := draw.randi_range(1, 30)
			places[id] = Rect2i(draw.randi_range(0, cols - 2), draw.randi_range(0, 40), 2, 3)
			var next := Pack.settle(places, id)
			if next.size() != 30 or not _clean(next, cols) or Pack.settle(next) != next:
				bad += 1
	_say("no tile covers another in 1200 random walls and 1200 moves", bad == 0, bad)
	var two := {1: Rect2i(0, 0, 4, 4), 2: Rect2i(0, 4, 4, 2)}
	two[2] = Rect2i(0, 1, 4, 2)
	_say("a tile drawn onto the upper half of another takes its place", Pack.settle(two, 2)[2].position.y == 0 and Pack.settle(two, 2)[1].position.y == 2, Pack.settle(two, 2))
	for x: Dictionary in Walls.made().ready:
		var list: Array = x.tiles.duplicate(true)
		for i in list.size():
			list[i].id = i + 1
		for cols: int in [12, 18]:
			var laid := Pack.lay(list, cols)
			_say("the ready wall %s lies as it was drawn on %d columns" % [x.id, cols], list.all(func(t: Dictionary) -> bool: return Pack.kept(t, cols) != null and laid[t.id] == Pack.kept(t, cols)), laid)

func _pages() -> void:
	var hud := _hud()
	var some := 0
	var parts := 0
	for d: Dictionary in Book.DOMAINS:
		for a: Dictionary in d.areas:
			for t: String in a.tabs:
				hud.open(a.of, {"tab": t})
				var p: PanelBase = hud._page.panel
				for i in 600:
					await get_tree().process_frame
					if p.whole:
						break
				await _frames(2)
				if not Excerpt.allowed(p):
					continue
				var all := Excerpt.sections(p)
				for i in all.size():
					if all[i].items.is_empty():
						continue
					var n := 0
					parts += 1
					var kinds: Array = []
					while Excerpt.nth(all[i], n) != null:
						var c := Excerpt.nth(all[i], n)
						kinds.append("%s %dx%d" % [c.get_script().get_global_name(), c.size.x, c.size.y])
						n += 1
					some += n
					if OS.has_environment("NI_LIST"):
						print("part  %s/%s %d \"%s\" %s" % [a.of, t, i, all[i].name, ", ".join(kinds)])
					hud.walls.list = [{"name": "", "tiles": []}] if hud.walls.list.is_empty() else hud.walls.list
					for k in range(-1, n):
						var s := Excerpt.spec(p, i, k)
						var back: Dictionary = JSON.parse_string(JSON.stringify(s))
						s.id = hud.walls.tiles().size() + 1
						var found := Excerpt.find(p, back.part)
						if found.is_empty() or found.items != all[i].items or k >= 0 and Excerpt.nth(found, k) == null:
							_say("%s/%s: the part \"%s\" %d is found again" % [a.of, t, all[i].name, k], false, back.part)
	_say("charts that can be pinned: %d, whole sections: %d" % [some, parts], some > 25 and parts > 150, [some, parts])
	hud.close()

func _hold(list: Array) -> void:
	var hud := _hud()
	hud.walls.list = [{"name": "trial", "tiles": []}]
	hud.walls.turn(0)
	for s: Dictionary in list:
		hud.walls.pin(s)

func _still(w: Wall) -> void:
	for i in 1800:
		await get_tree().process_frame
		if w.spent.has("all"):
			return
	_say("the wall came to rest", false, w.spent)

func _told(w: Wall) -> Array:
	return w._tiles.values().map(func(t: Tile) -> String: return "%s: %s" % [t.title.text, t.field.inner.get_class() if t.field.inner else "nothing"])

func _run() -> void:
	_layout()
	await Watch.entered(await Game.new_game({"mode": "play", "country": "POL", "lang": "en", "turn_months": 1, "seed": 7, "name": "Wall"}))
	await _frames(10)
	Screen.width = "wide"
	get_window().size = Vector2i(3440, 1440)
	for i in 2:
		await Watch.turn()
	await _frames(20)
	await _pages()
	var hud := _hud()
	hud.hang(true)
	for x: Dictionary in Walls.made().ready:
		hud.walls.list = []
		hud.walls.take(x.id)
		await _frames(2)
		await _still(hud.wall)
		var bare: Array = hud.wall._tiles.values().filter(func(t: Tile) -> bool: return t.field.inner == null or t.field.inner is Label and t.field.inner.text == Kit.t("wall.gone"))
		_say("every tile of the ready wall %s is filled" % x.id, bare.is_empty(), bare.map(func(t: Tile) -> String: return "%s: %s" % [t.title.text, t.field.inner.text if t.field.inner else "nothing"]))
	await _hands(hud)
	await _many(hud)
	Watch.finish(get_tree(), _wrong)

func _mouse(to: Vector2, down := 0) -> void:
	var e: InputEventMouse = InputEventMouseButton.new() if down != 0 else InputEventMouseMotion.new()
	e.position = to
	e.global_position = to
	if down != 0:
		e.button_index = MOUSE_BUTTON_LEFT
		e.pressed = down > 0
	get_viewport().push_input(e, true)
	await _frames(1)

func _pull(from: Vector2, to: Vector2) -> void:
	await _mouse(from)
	await _mouse(from, 1)
	for i in 8:
		await _mouse(from.lerp(to, (i + 1) / 8.0))
	await _mouse(to, -1)
	await _frames(3)

func _kept() -> Array:
	return (await Net.ask("wall.read")).result

func _hands(hud: Shell) -> void:
	var w := hud.wall
	hud.walls.list = []
	for x: Dictionary in [{"kind": "figure", "topic": "inflation"}, {"kind": "figure", "topic": "growth"}, {"kind": "news", "own": false, "about": "all"}]:
		Game.pinned.emit(x)
	await _frames(3)
	_say("three pinned tiles lie side by side", w._places.values().map(func(r: Rect2i) -> int: return r.position.x) == [0, 3, 6], w._places)
	Game.pinned.emit({"kind": "figure", "topic": "growth"})
	_say("the same tile is not pinned twice", hud.walls.tiles().size() == 3, hud.walls.tiles().size())
	var one: Tile = w._tiles[1]
	var two: Tile = w._tiles[2]
	get_child(0).close_modal()
	await _frames(2)
	await _pull(one.global_position + Vector2(60, 20), two.global_position + Vector2(90, 20) + Vector2(0, 160))
	_say("a tile drawn by its head lands under the pointer", w._places[1] == Rect2i(3, 2, 3, 2), w._places)
	await _pull(one.global_position + one.size - Vector2(8, 8), one.global_position + one.size + Vector2(120, 130))
	_say("a tile drawn by its corner grows", w._places[1].size == Vector2i(4, 4), w._places)
	await _frames(20)
	var kept: Array = await _kept()
	_say("the game keeps the place", kept[0].tiles[0].at[str(w._cols)].map(func(n: float) -> int: return int(n)) == [w._places[1].position.x, w._places[1].position.y, w._places[1].size.x, w._places[1].size.y], [kept, w._places])
	hud.walls.start("Second")
	await _frames(3)
	_say("a new wall is empty and greets", hud.walls.tiles().is_empty() and w._welcome != null)
	hud.walls.turn(0)
	await _frames(3)
	var other: Control = w._names.get_children().filter(func(b: Control) -> bool: return int(b.get_meta("wall", -1)) == 1)[0]
	await _pull(w._tiles[2].global_position + Vector2(60, 20), other.get_global_rect().get_center())
	_say("a tile let go over the name of a wall moves to it", hud.walls.list[0].tiles.size() == 2 and hud.walls.list[1].tiles.size() == 1 and str(hud.walls.list[1].tiles[0].topic) == "growth", hud.walls.list)
	hud.walls.rename("First")
	await _frames(20)
	kept = await _kept()
	_say("the game keeps the names and the walls", kept.size() == 2 and kept[0].name == "First" and kept[1].name == "Second" and kept[1].tiles.size() == 1, kept)
	Game.open_panel.emit("chronicle", {"tab": "beside"})
	await _frames(60)
	_say("the wall stands beside an open page", w.visible and w.position.x > 1000.0 and w._cols == 6, [w.visible, w.position, w._cols])
	hud.close()
	await _frames(3)
	hud.walls.drop()
	hud.walls.drop()
	_say("a dropped wall is gone", hud.walls.list.is_empty() and w._welcome != null, hud.walls.list)

func _many(hud: Shell) -> void:
	var list: Array = []
	for x: Dictionary in Walls.made().ready:
		for t: Dictionary in x.tiles:
			if list.size() < 30 and not list.any(func(s: Dictionary) -> bool: return Walls.same(s, t)):
				list.append(t.duplicate(true))
	_hold(list)
	await _frames(2)
	await _still(hud.wall)
	_say("the wall of the trial has thirty tiles", hud.wall._tiles.size() == 30, hud.wall._tiles.size())
	for on: bool in [false, true, false, true]:
		hud.hang(on)
		await _frames(4)
		if on:
			await _still(hud.wall)
		hud.wall.spent = {}
		var began := Time.get_ticks_msec()
		await Watch.turn()
		var month := Time.get_ticks_msec() - began
		var slow := 0
		var last := Time.get_ticks_usec()
		for i in 1800:
			await get_tree().process_frame
			slow = maxi(slow, Time.get_ticks_usec() - last)
			last = Time.get_ticks_usec()
			if not on and i > 60 or hud.wall.spent.has("all"):
				break
		print("time  wall %s: the month %d ms, the longest frame after it %.1f ms, %s" % ["open" if on else "shut", month, slow / 1000.0, hud.wall.spent])
