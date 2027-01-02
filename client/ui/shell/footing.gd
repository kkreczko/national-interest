class_name Footing
extends MarginContainer

const GOALS := 3
var slim := false
var _box := Kit.col(6)
var _serial := 0
var _goals: Array = []

func _ready() -> void:
	for side: Array in [["margin_left", 14], ["margin_right", 14], ["margin_top", 10], ["margin_bottom", 12]]:
		add_theme_constant_override(side[0], side[1])
	add_child(_box)
	visible = false
	Game.refreshed.connect(check)
	Game.guide_switched.connect(check)
	check()

func set_slim(on: bool) -> void:
	slim = on
	visible = not slim and _box.get_child_count() > 0

func check() -> void:
	_serial += 1
	var now := _serial
	if Game.mode() != "play" or not Game.has_game():
		_fill([], 0, 0)
		return
	var g: Dictionary = await Net.ask("guide.goals", {"lang": I18n.lang, "brief": true})
	if not is_inside_tree() or now != _serial:
		return
	_goals = g.result.goals.filter(func(x: Dictionary) -> bool: return x.kept == null).slice(0, GOALS) if g.ok else []
	if not Guided.on():
		_fill([], 0, 0)
		return
	var r: Dictionary = await Net.ask("guide.tasks", {"lang": I18n.lang})
	if not is_inside_tree() or now != _serial:
		return
	if not r.ok:
		_fill([], 0, 0)
		return
	_fill(r.result.tasks.filter(func(x: Dictionary) -> bool: return x.done == null).slice(0, int(r.result.shown)), int(r.result.done), r.result.tasks.size())

func _fill(open: Array, done: int, all: int) -> void:
	Kit.clear(_box)
	_aims()
	if open.is_empty():
		visible = not slim and not _goals.is_empty()
		return
	_box.add_child(Kit.rule())
	var head := Kit.link(Kit.t("tab.tasks"), _go, 17)
	_box.add_child(Cards.skip(Kit.row([Kit.wide(head), Kit.text("%d / %d" % [done, all], 15, Look.TEXT_DIM), Kit.cross(func() -> void: Guided.turn(false))], 8)))
	for x: Dictionary in open:
		var b := Kit.link(str(x.title), _go, 15)
		b.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		_box.add_child(Cards.skip(Kit.row([Poster.hold(Poster.top(Sign.of("onward", 11.0, Look.TEXT_DIM)), 14), Kit.wide(b)], 4)))
	visible = not slim

func _go() -> void:
	Game.open_panel.emit("guide", {"tab": "tasks"})

func _aims() -> void:
	if _goals.is_empty():
		return
	_box.add_child(Kit.rule())
	var to := func() -> void: Game.open_panel.emit("guide", {"tab": "goals"})
	_box.add_child(Cards.skip(Kit.link(Kit.t("tab.goals"), to, 17)))
	for x: Dictionary in _goals:
		var b := Kit.link(GoalsPage._words(x), to, 15)
		b.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		var bar := ScaleBar.of([[float(x.done), Look.TEXT]], 1.0, [float(x.time)] if float(x.time) > 0.0 else [], 5.0)
		_box.add_child(Cards.skip(Kit.row([Kit.wide(b), Kit.text(I18n.percent(float(x.done), 0), 15, Look.fill(Look.RED) if x.state == "late" else Look.TEXT_DIM)], 6)))
		_box.add_child(Cards.skip(bar))
