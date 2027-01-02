class_name Inbox
extends VBoxContainer

signal changed
const SHOWN := 3
static var _known := {}
static var _later := {}
static var _tucked := {}
var calls: Array = []
var calm: Array = []
var _serial := 0

func _ready() -> void:
	add_theme_constant_override("separation", 8)
	alignment = BoxContainer.ALIGNMENT_BEGIN
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	Game.refreshed.connect(check)
	check()

static func tag(id: String) -> String:
	return "%s/%d/%s" % [Game.status.get("meta", {}).get("name", ""), int(Game.status.get("meta", {}).get("born", 0)), id]

static func turn() -> int:
	for p in Game.status.get("meta", {}).get("players", []):
		if int(p.id) == Game.player:
			return maxi(int(p.turn_months), 1)
	return 1

func check() -> void:
	if Game.mode() != "play" or not Game.has_game():
		return
	_serial += 1
	var serial := _serial
	var r: Dictionary = await Net.ask("cabinet.inbox", {"country": Game.me()})
	if not is_inside_tree() or serial != _serial or not r.ok:
		return
	calls = r.result.calls
	calm = r.result.calm
	_fill()
	changed.emit()

func urgent() -> Array:
	return calls.filter(func(x: Dictionary) -> bool: return x.press == "stop" and _later.get(tag(x.id), -1) != Game.date())

func pressing() -> Array:
	return calls.filter(func(x: Dictionary) -> bool: return x.press == "stop" and int(x.due) < Game.date() + turn())

func ids(kind := "") -> Array:
	return calls.filter(func(x: Dictionary) -> bool: return x["class"] == kind or kind == "" and not x.handled).map(func(x: Dictionary) -> String: return x.id)

static func put_off(id: String) -> void:
	_later[tag(id)] = Game.date()

func _fill() -> void:
	Kit.clear(self)
	var corner: Array = calls.filter(func(x: Dictionary) -> bool: return x.press != "tray" and not _tucked.has(tag(x.id)))
	var fresh := ""
	for x: Dictionary in calls:
		if not _known.has(tag(x.id)):
			if fresh == "" and not x.handled:
				fresh = str(x["class"])
			_known[tag(x.id)] = true
	if fresh != "":
		Sound.play(Sound.matter(fresh))
	for x: Dictionary in corner.slice(0, SHOWN):
		add_child(_notice(x))
	if calls.size() > mini(corner.size(), SHOWN):
		var b := Kit.button(Kit.t("ui.inbox.tray", {"n": calls.size()}), func() -> void: Game.open_panel.emit("cabinet", {"tab": "matters"}))
		Look.dress(b, "night")
		b.focus_mode = Control.FOCUS_NONE
		b.size_flags_horizontal = Control.SIZE_SHRINK_END
		var kinds := {}
		for x in calls:
			kinds[x.class_name] = int(kinds.get(x.class_name, 0)) + 1
		b.tooltip_text = "\n".join(kinds.keys().map(func(k: String) -> String: return "%s: %d" % [k, kinds[k]]))
		add_child(b)

func _notice(x: Dictionary) -> Control:
	var c := Kit.col(7)
	var date := CallSheet.due(x)
	date.add_theme_color_override("font_color", Look.BRIGHT_RED if x.left <= 1 else Look.BRASS)
	c.add_child(Kit.row([Kit.wide(CallSheet.asker(x, 34, true)), date], 10))
	c.add_child(Kit.para(RichCard.plain(str(x.title)), 17, Look.IVORY, Look.caps_bold))
	var open := Kit.button(Kit.t("ui.inbox.open"), func() -> void: Game.open_panel.emit("inbox", {"call": x.id}))
	Look.dress(open, "seal")
	var later := Kit.button(Kit.t("ui.inbox.tuck"), func() -> void:
		_tucked[tag(x.id)] = true
		_fill())
	Look.dress(later, "night")
	for b: Button in [open, later]:
		b.focus_mode = Control.FOCUS_NONE
		b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	open.tooltip_text = Kit.t("ui.inbox.lapse", {"date": I18n.date(int(x.due)), "what": Reins.first(str(x.lapse))})
	c.add_child(Kit.row([open, later], 8))
	var p := PanelContainer.new()
	p.add_theme_stylebox_override("panel", Look.plate("dark", 16, 11))
	p.custom_minimum_size.x = 372
	p.add_child(c)
	return p
