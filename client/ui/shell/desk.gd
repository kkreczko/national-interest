class_name Desk
extends Inbox

const WIDE := 300.0
const SLIM := 128.0
const FACE := 48.0
var slim := false

func _ready() -> void:
	super._ready()
	add_theme_constant_override("separation", 3)
	size_flags_horizontal = Control.SIZE_EXPAND_FILL

func check() -> void:
	if Game.mode() == "play" and Game.has_game():
		await Posts.learn()
		if is_inside_tree():
			await super.check()

func set_slim(on: bool) -> void:
	if slim != on:
		slim = on
		_fill()

func _fill() -> void:
	Kit.clear(self)
	var fresh := ""
	for x: Dictionary in calls:
		if not _known.has(tag(x.id)):
			if fresh == "" and not x.handled:
				fresh = str(x["class"])
			_known[tag(x.id)] = true
	if fresh != "":
		Sound.play(Sound.matter(fresh))
	for x: Dictionary in calls:
		add_child(_entry(x))
	if Game.mode() == "play" and Game.has_game():
		if calls.is_empty():
			_remark(Kit.t("ui.matters.none"))
		if not calm.is_empty() and not slim:
			_remark(Kit.t("council.calm", {"list": ", ".join(calm.map(func(x: Dictionary) -> String: return str(x.name)))}))

func _remark(s: String) -> void:
	var pad := MarginContainer.new()
	for side: String in ["margin_left", "margin_right"]:
		pad.add_theme_constant_override(side, 14)
	for side: String in ["margin_top", "margin_bottom"]:
		pad.add_theme_constant_override(side, 8)
	pad.add_child(Cards.skip(Kit.para(s, 13 if slim else 15, Look.TEXT_DIM)))
	add_child(pad)

static func face(x: Dictionary, wide: float) -> Control:
	if x.who != null:
		return Posts.token(x.who, wide, Posts.abroad(x))
	if x.asks != null and str(x.asks.ref).begins_with("country:"):
		return Medallion.state(int(str(x.asks.ref).get_slice(":", 1)), wide)
	return Sign.of("state", wide)

static func whose(x: Dictionary) -> String:
	return Reins.first(str(x.from if x.from != null else x.class_name))

static func asker(x: Dictionary) -> String:
	return "%s, %s" % [x.who.name, x.from if x.from != null else x.class_name] if x.who != null else whose(x)

static func budget(effects: Array) -> String:
	var sums := {}
	for e: Dictionary in effects:
		sums[e.key] = float(e.value)
	if not sums.has("budget"):
		return ""
	var v: float = sums.budget
	return Kit.t("council.budget.gain" if v > 0.0 else "council.budget.loss", {"n": I18n.local(absf(v)), "share": I18n.percent(absf(float(sums.get("budget_share", 0.0))), 2)})

static func price(x: Dictionary) -> String:
	if x.proposal == null or x.replies.is_empty() or x.replies[0].preview == null:
		return ""
	var cost: Dictionary = x.replies[0].preview.cost
	var parts: Array = []
	if float(cost.money) > 0.0:
		parts.append(I18n.local(float(cost.money)))
	if float(cost.capital) > 0.0:
		parts.append(Kit.t("council.capital", {"n": I18n.num(float(cost.capital), 0)}))
	return Kit.t("council.cost", {"list": ", ".join(parts)}) if not parts.is_empty() else ""

static func said(x: Dictionary) -> Array:
	var out: Array = []
	for s: String in [budget(x.effects), price(x)]:
		if s != "":
			out.append([s, Look.TEXT])
	if not x.now.is_empty():
		out.append([RichCard.plain(str(x.now[0])), Look.TEXT_DIM])
	if not x.stakes.is_empty() and x.proposal == null:
		out.append([RichCard.plain(str(x.stakes[0])), Look.TEXT])
	return out

func _entry(x: Dictionary) -> Control:
	var b := Button.new()
	b.focus_mode = Control.FOCUS_NONE
	b.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for st: Array in [["normal", Look.SHEET if slim else Look.CARD], ["hover", Look.NIGHT_RULE], ["pressed", Look.NIGHT_RULE]]:
		b.add_theme_stylebox_override(st[0], Look.box(st[1], Color.TRANSPARENT, 0, 0))
	b.pressed.connect(func() -> void: Game.open_panel.emit("inbox", {"call": x.id}))
	b.tooltip_text = "%s\n%s\n%s" % [asker(x), RichCard.plain(str(x.title)), Kit.t("ui.matters.due", {"date": I18n.date(int(x.due))})]
	var inner: Control
	var months := Months.of(int(x.left), 3 if slim else 6)
	if slim:
		var c := Kit.col(6)
		var f := face(x, FACE)
		f.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
		months.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
		var title := Kit.para(RichCard.plain(str(x.title)), 13, Look.TEXT, Look.ui_medium)
		title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		title.max_lines_visible = 3
		title.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		title.custom_minimum_size.x = SLIM - 20.0
		c.add_child(f)
		c.add_child(title)
		c.add_child(months)
		inner = c
	else:
		var words := Kit.col(3)
		words.add_child(Kit.para(asker(x), 13, Look.TEXT_DIM))
		words.add_child(Kit.para(RichCard.plain(str(x.title)), 15, Look.TEXT, Look.ui_bold))
		for s: Array in said(x):
			words.add_child(Kit.para(s[0], 13, s[1]))
		words.add_child(Kit.gap(1))
		words.add_child(Kit.row([months, Kit.text(I18n.date(int(x.due)), 13, Look.RED if x.left <= 1 else Look.TEXT_DIM)], 8))
		var f := face(x, FACE)
		f.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
		inner = Kit.row([f, words], 12)
	var pad := MarginContainer.new()
	for side: Array in [["margin_left", 10 if slim else 14], ["margin_right", 10 if slim else 12], ["margin_top", 12], ["margin_bottom", 12]]:
		pad.add_theme_constant_override(side[0], side[1])
	pad.add_child(inner)
	pad.set_anchors_and_offsets_preset(Control.PRESET_TOP_WIDE)
	for c: Control in pad.find_children("*", "Control", true, false) + [pad]:
		c.mouse_filter = Control.MOUSE_FILTER_IGNORE
	b.add_child(pad)
	var fit := func() -> void: b.custom_minimum_size.y = pad.get_combined_minimum_size().y
	pad.minimum_size_changed.connect(fit)
	pad.resized.connect(fit)
	fit.call()
	return b
