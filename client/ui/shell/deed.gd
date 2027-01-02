class_name Deed
extends Button

const PAD := 12.0
var entry_of := {}
var _pad := MarginContainer.new()
var _words := Kit.col(2)
var _foot: Control

static func entry(x: Variant) -> Dictionary:
	if x is Dictionary:
		return x
	if x is Button and x.has_meta("deed"):
		var d: Dictionary = x.get_meta("deed")
		var out := {"id": d.id, "title": d.label if d.label != "" else Game.action_text(d.id), "text": said(d.id), "order": {"action": d.id, "params": d.params}, "own": true}
		x.free()
		return out
	if x is Button and not x is OptionButton and not x is CheckBox:
		var out := {"id": "", "title": x.text, "text": "", "run": x.pressed.get_connections()[0].callable, "own": true, "shut": x.disabled}
		if x.has_meta("card"):
			out.card = [x.get_meta("card"), str(x.get_meta("card_subject", "")), x.get_meta("card_params", {})]
		x.free()
		return out
	return {"control": x}

static func main(x: Variant) -> Dictionary:
	return entry(x).merged({"main": true}, true)

static func toward(id: String, kind: String, at: int, words := "") -> Variant:
	for q: Dictionary in Game.action_def(id).get("params", []):
		if q.type == kind and not q.optional and (kind != "country" or q.id in ["country", "to", "target"]):
			return {"id": id, "title": words if words != "" else Game.action_text(id), "text": said(id), "order": {"action": id, "params": {q.id: at}}, "own": true}
	return null

static func said(id: String) -> String:
	return Game.action_text(id, true) if I18n.has("action.%s.desc" % id) else ""

static func of(x: Dictionary) -> Deed:
	var d := Deed.new()
	d.entry_of = x
	d.focus_mode = Control.FOCUS_NONE
	d.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	d.pressed.connect(func() -> void: Way.go(x))
	for side: String in ["margin_left", "margin_right"]:
		d._pad.add_theme_constant_override(side, int(PAD))
	for side: String in ["margin_top", "margin_bottom"]:
		d._pad.add_theme_constant_override(side, 9)
	d._pad.set_anchors_and_offsets_preset(Control.PRESET_TOP_WIDE)
	d.add_child(d._pad)
	d._pad.minimum_size_changed.connect(d._fit)
	d._pad.resized.connect(d._fit)
	d.lay(str(x.blocked) if x.get("blocked") != null else "")
	if x.get("order") is Dictionary:
		Cards.attach(d, "action." + str(x.order.get("action", x.id)), "", x.order.get("params", {}))
	elif x.has("card"):
		Cards.attach(d, x.card[0], x.card[1], x.card[2])
	else:
		Cards.skip(d)
	return d

func lay(why: String, still := false) -> void:
	var x := entry_of
	var blocked := why != ""
	var main: bool = x.get("main", false)
	disabled = blocked and not still or x.get("shut", false)
	mouse_default_cursor_shape = Control.CURSOR_ARROW if disabled else Control.CURSOR_POINTING_HAND
	var rest := Look.TEXT if main else Look.CARD
	for st: Array in [["normal", rest if not blocked else Look.SHEET], ["hover", Look.NIGHT_RULE if not main else Color("fdf8ee")], ["pressed", Look.NIGHT_RULE if not main else Color("fdf8ee")], ["disabled", Look.SHEET]]:
		var box := Look.box(st[1], Look.NIGHT_RULE if blocked or disabled else Color.TRANSPARENT, 0, 0)
		box.set_border_width_all(2 if blocked or disabled else 0)
		add_theme_stylebox_override(st[0], box)
	Kit.clear(_pad)
	_words = Kit.col(2)
	var ink := Look.TEXT_DIM if blocked or disabled else Look.OVER if main else Look.TEXT
	var soft := Look.OVER if main and not disabled else Look.TEXT_DIM
	_words.add_child(Kit.para(Poster.capital(RichCard.plain(str(x.title))), 15, ink, Look.ui_bold))
	var text := RichCard.plain(str(x.get("text", "")))
	if text != "" and text != str(x.title):
		var about := Kit.para(text, 13, soft)
		if not x.get("full", false):
			about.max_lines_visible = 3
			about.text_overrun_behavior = TextServer.OVERRUN_TRIM_WORD_ELLIPSIS
		_words.add_child(about)
	if x.get("foot", "") != "":
		_words.add_child(Kit.para(str(x.foot), 13, soft))
	if blocked:
		_words.add_child(Kit.row([Poster.top(Sign.of("minus", 13, Look.TEXT)), Kit.para(I18n.error(why), 13, Look.TEXT)], 7))
	var parts: Array = [Kit.wide(_words)] if blocked else [Kit.wide(_words), Sign.of("onward", 12, soft)]
	if x.has("mark"):
		parts.push_front(Poster.hold(Poster.top(x.mark), 50))
	_pad.add_child(Kit.row(parts, 8))
	_hush()
	_fit()

func _hush() -> void:
	for c: Control in _pad.find_children("*", "Control", true, false) + [_pad]:
		c.mouse_filter = Control.MOUSE_FILTER_IGNORE

func complete() -> bool:
	if not entry_of.get("order") is Dictionary or entry_of.get("blocked") != null:
		return false
	var given: Dictionary = entry_of.order.get("params", {})
	return Game.action_def(str(entry_of.order.action)).get("params", []).all(func(p: Dictionary) -> bool: return p.optional or given.has(p.id))

func price() -> void:
	var o: Dictionary = entry_of.order
	var r: Dictionary = await Net.ask("action.preview", {"action": o.action, "params": o.get("params", {}), "country": Game.me()})
	if not is_inside_tree():
		return
	if not r.ok and Game.action_def(str(o.action)).get("params", []).any(func(p: Dictionary) -> bool: return str(r.error) == I18n.error("missing parameter “%s”" % p.id)):
		return
	if not r.ok:
		var given: Dictionary = o.get("params", {})
		lay(str(r.error), Game.action_def(str(o.action)).get("params", []).any(func(p: Dictionary) -> bool: return p.optional and not given.has(p.id)))
		return
	var cost: Dictionary = r.result.cost
	var words: Array[String] = []
	if absf(cost.capital) > 0.05 and Game.mode() != "editor":
		words.append(Kit.t("deeds.capital", {"n": I18n.num(cost.capital, 0)}))
	if absf(cost.money) > 0.0001:
		words.append(I18n.local(cost.money))
	if absf(cost.covert) > 0.05:
		words.append(Kit.t("deeds.covert", {"n": I18n.num(cost.covert, 0)}))
	if r.result.success != null:
		words.append(Kit.t("deeds.success", {"n": I18n.percent(r.result.success, 0)}))
	if words.is_empty():
		return
	_words.add_child(Kit.para(Kit.t("deeds.cost", {"what": ", ".join(words)}) if r.result.success == null or words.size() > 1 else words[0], 13, Look.TEXT, Look.ui_medium))
	_hush()
	_fit()

func _fit() -> void:
	custom_minimum_size.y = _pad.get_combined_minimum_size().y

static func sorted(list: Array) -> Array:
	return list.filter(func(x: Dictionary) -> bool: return x.get("blocked") == null) + list.filter(func(x: Dictionary) -> bool: return x.get("blocked") != null)
