extends Node

const Watch := preload("res://dev/watch.gd")
const WAIT := 900
var _wrong := 0

func _ready() -> void:
	Watch.start()
	get_window().size = Vector2i(1920, 1080)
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

func _whole() -> PanelBase:
	var p: PanelBase = _hud()._page.panel
	for i in WAIT:
		await get_tree().process_frame
		if not is_instance_valid(p) or p.whole:
			break
	await _frames()
	return p

func _pages() -> void:
	var left: Array = []
	var empty: Array = []
	var shown := 0
	for d: Dictionary in Book.DOMAINS:
		for a: Dictionary in d.areas:
			for t: String in a.tabs:
				_hud().open(a.of, {"tab": t})
				var p: PanelBase = await _whole()
				shown += 1
				if a.of != "decisions":
					_shut(p.body, "%s/%s" % [a.of, t], left)
				if a.of != "decisions" and not _hud()._deeds.visible:
					empty.append("%s/%s" % [a.of, t])
	_say("pages opened from the menu: %d, no order left between the data" % shown, left.is_empty(), left)
	_say("every page has the block of actions", empty.is_empty(), empty)

func _shut(c: Node, page: String, out: Array) -> void:
	for b in c.find_children("*", "Button", true, false):
		if not b is OptionButton and (b.has_meta("deed") or str(b.get_meta("card", "")).begins_with("action.")) and b.is_visible_in_tree():
			out.append("%s: %s" % [page, b.text if b.text != "" else b.get_meta("card", "")])

func _menu() -> void:
	var twice := {}
	var lost: Array = []
	for d: Dictionary in Book.DOMAINS:
		for a: Dictionary in d.areas:
			for t: String in a.tabs:
				var k := "%s/%s" % [a.of, t]
				twice[k] = int(twice.get(k, 0)) + 1
	for of: String in ["decisions", "cabinet", "law", "powers", "budget", "economy", "exchange", "tech", "society", "climate", "people", "foreign", "intel", "military", "chronicle", "guide", "interest"]:
		for t: String in Book.open_tabs(of):
			if not twice.has("%s/%s" % [of, t]) and "%s/%s" % [of, t] != "people/card":
				lost.append("%s/%s" % [of, t])
	_say("each page stands in the menu once", twice.values().all(func(n: int) -> bool: return n == 1), twice)
	_say("no page is out of the menu", lost.is_empty(), lost)

func _search() -> void:
	_hud().find()
	await _frames()
	var f: Finder = _hud()._finder
	for i in WAIT:
		await get_tree().process_frame
		if not f._all.is_empty():
			break
	var orders: Array = f._all.filter(func(x: Dictionary) -> bool: return x.kind == "action")
	_say("orders in the search: %d, as many as the server gives" % orders.size(), orders.size() == (await Way.actions())[1].size())
	var hidden: Array = []
	for x: Dictionary in f._all.filter(func(x: Dictionary) -> bool: return x.kind in ["action", "page", "country"]):
		for k: String in x.keys:
			if not Finder.sift(f._all, k).slice(0, Finder.SHOWN).any(func(y: Dictionary) -> bool: return y.title == x.title):
				hidden.append(k)
	_say("every order, page and state is found by either of its names", hidden.is_empty(), hidden)
	_hud().find()
	await _frames()
	_say("the same key closes the search", not is_instance_valid(_hud()._finder))

func _alerts() -> void:
	var got: Array = await Way.alerts()
	_say("alerts come from the server: %d" % got[1].size(), got[0] and not got[1].is_empty())
	for x: Dictionary in got[1]:
		_hud().close()
		Way.go(x)
		await _frames(10)
		var page := str(x.open.page).get_slice("/", 0)
		_say("an alert leads to %s: %s" % [x.open.page, x.title], page == "inbox" or _hud().is_open() and _hud()._page.key == page)
		get_child(0).close_modal()

func _slide() -> void:
	_hud().close()
	_hud().open("budget", {"tab": "revenue"})
	await _whole()
	var at: float = _hud()._page.position.x
	_hud().glide()
	var seen: Array = [_hud()._page.position.x]
	for i in 600:
		await get_tree().process_frame
		seen.append(_hud()._page.position.x)
		if is_equal_approx(seen[-1], at):
			break
	var on := range(1, seen.size()).all(func(i: int) -> bool: return seen[i] >= seen[i - 1])
	_say("the page slides in from the left and stops in its place", seen[0] < at - 300.0 and on and is_equal_approx(seen[-1], at), [seen[0], seen[-1], at])

func _run() -> void:
	await Watch.entered(await Game.new_game({"mode": "play", "country": "POL", "lang": "pl", "turn_months": 1, "seed": 7, "name": "Layout"}))
	await _frames(10)
	_menu()
	await _alerts()
	await _search()
	await _slide()
	for i in int(OS.get_environment("NI_TURNS")):
		await Watch.turn()
	await get_tree().create_timer(2.0).timeout
	get_child(0).close_modal()
	await _pages()
	get_tree().root.propagate_notification(NOTIFICATION_WM_CLOSE_REQUEST)
	Watch.finish(get_tree(), _wrong)
