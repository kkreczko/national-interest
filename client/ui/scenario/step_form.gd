class_name StepForm
extends VBoxContainer

signal closed
var kind := "action"
var step := {}
var _box := Kit.col(10)

static func create(k: String, from := {}) -> StepForm:
	var f := StepForm.new()
	f.kind = k
	f.step = from.duplicate(true)
	return f

func _ready() -> void:
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	add_theme_constant_override("separation", 10)
	add_child(Kit.text(Kit.t("scenario.who_acts"), 14, Look.TEXT_DIM))
	var who := AimPicker.create(step.get("by"), false, Kit.t("scenario.led") if Draft.now.country != null else Kit.t("scenario.nobody_yet"))
	who.changed.connect(func(v: Variant) -> void: step.by = v)
	add_child(who)
	add_child(Kit.line())
	if kind == "law":
		add_child(_box)
		_law()
		return
	var known: Array = Draft.actions.filter(func(a: String) -> bool: return not a.begins_with("god."))
	known.sort_custom(func(a: String, b: String) -> bool: return Game.action_text(a).naturalnocasecmp_to(Game.action_text(b)) < 0)
	if step.get("do") == null:
		var find := LineEdit.new()
		find.placeholder_text = Kit.t("ui.search")
		var list := ItemList.new()
		list.custom_minimum_size.y = 230
		var shown: Array = []
		var fill := func(q: String) -> void:
			list.clear()
			shown.clear()
			for a: String in known:
				if q == "" or Game.action_text(a).to_lower().contains(q.to_lower()):
					shown.append(a)
					list.add_item(Game.action_text(a))
		fill.call("")
		find.text_changed.connect(fill)
		list.item_selected.connect(func(i: int) -> void:
			step.do = shown[i]
			step.with = {}
			_action())
		add_child(find)
		add_child(list)
	add_child(_box)
	if step.get("do") != null:
		_action()

func _action() -> void:
	Kit.clear(_box)
	_box.add_child(Kit.heading(Game.action_text(step.do), "action." + str(step.do)))
	var f := ActionForm.create(str(step.do))
	f.compose(step.get("with", {}) if step.get("with") is Dictionary else {}, _by)
	f.composed.connect(_put)
	f.cancelled.connect(func() -> void: closed.emit())
	_box.add_child(f)

func _by() -> Variant:
	return step.get("by")

func _law() -> void:
	var l: Dictionary = step.get("law", Draft.words())
	var out := Kit.col(4)
	var tried := {"n": 0}
	for lang in [I18n.lang, "en" if I18n.lang == "pl" else "pl"]:
		_box.add_child(Kit.text(Kit.t("scenario.law." + lang), 14, Look.TEXT_DIM))
		var t := TextEdit.new()
		t.custom_minimum_size.y = 84
		t.wrap_mode = TextEdit.LINE_WRAPPING_BOUNDARY
		t.text = str(l.get(lang, ""))
		t.text_changed.connect(func() -> void:
			l[lang] = t.text
			tried.n += 1
			var mine: int = tried.n
			await get_tree().create_timer(0.6).timeout
			if is_inside_tree() and mine == tried.n:
				_read(out, l))
		_box.add_child(t)
	_box.add_child(Kit.dim(Kit.t("scenario.law.about"), 14))
	_box.add_child(Kit.card(out))
	_read(out, l)
	_box.add_child(Kit.row([Kit.button(Kit.t("scenario.put"), func() -> void:
		if str(l.pl).strip_edges() + str(l.en).strip_edges() == "":
			Game.notice.emit(I18n.error("write the law"), true)
			return
		var s := {"law": l}
		if step.get("by") != null:
			s.by = step.by
		_put(s), true), Kit.button(Kit.t("ui.cancel"), func() -> void: closed.emit())]))

func _read(out: VBoxContainer, l: Dictionary) -> void:
	Kit.clear(out)
	out.add_child(Kit.dim(Kit.t("scenario.law.empty"), 14))
	var say: String = l.pl if str(l.pl).strip_edges() != "" else l.en
	if say.strip_edges() == "":
		return
	var at := Draft.state(step.by) if step.get("by") is String else Draft.lead()
	var r: Dictionary = await Net.ask("politics.plan", {"text": say, "country": at if at >= 0 else Game.me()})
	if not is_instance_valid(out) or not out.is_inside_tree():
		return
	Kit.clear(out)
	if not r.ok:
		out.add_child(Kit.para(r.error, 14, Look.AMBER))
		return
	for p in r.result.points:
		for x in p.changes:
			out.add_child(Kit.para("• " + str(x), 15))
		for a in p.actions:
			out.add_child(Kit.para("• " + str(a.name), 15))
		for x in p.unsupported:
			out.add_child(Kit.para(Kit.t("ui.law.unsupported", {"what": str(x)}), 14, Look.AMBER))
		if p.changes.is_empty() and p.actions.is_empty() and p.unsupported.is_empty():
			out.add_child(Kit.para(Kit.t("ui.law.nothing"), 14, Look.AMBER))

func _put(s: Dictionary) -> void:
	Draft.put(s)
	closed.emit()
