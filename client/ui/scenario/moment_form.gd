class_name MomentForm
extends VBoxContainer

signal closed
const KINDS := ["figure", "event", "war", "alive", "regime"]
var moment := {}
var index := -1
var _list := Kit.col(8)

static func create(i: int) -> MomentForm:
	var f := MomentForm.new()
	f.index = i
	f.moment = Draft.now.timeline[i].duplicate(true) if i >= 0 else {"after": 6, "steps": []}
	return f

func _ready() -> void:
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	add_theme_constant_override("separation", 10)
	var months: int = int(moment.get("after", 1))
	if moment.get("at") != null and str(moment.at).contains("-"):
		var d := str(moment.at).split("-")
		months = maxi(1, int(d[0]) * 12 + int(d[1]) - 1 - int(Draft.now.start) * 12)
	var dated: bool = moment.get("at") != null
	var timed: bool = dated or moment.get("after") != null
	var on := CheckBox.new()
	on.text = Kit.t("scenario.not_before")
	on.button_pressed = timed
	var spin := NumberField.new()
	spin.min_value = 1
	spin.max_value = 1200
	spin.value = months
	spin.suffix = Kit.t("unit.field.months")
	var date := Kit.dim("", 15)
	var set_time := func() -> void:
		moment.erase("at")
		moment.erase("after")
		if on.button_pressed:
			moment.after = int(spin.value)
		spin.editable = on.button_pressed
		date.text = I18n.date(int(Draft.now.start) * 12 + int(spin.value)) if on.button_pressed else ""
	on.toggled.connect(func(_x: bool) -> void: set_time.call())
	spin.value_changed.connect(func(_x: float) -> void: set_time.call())
	set_time.call()
	add_child(Kit.row([on, spin, date]))
	add_child(Kit.heading(Kit.t("scenario.conditions")))
	add_child(Kit.dim(Kit.t("scenario.conditions.about"), 14))
	add_child(_list)
	var o := OptionButton.new()
	o.add_item(Kit.t("scenario.add_condition"))
	for k: String in KINDS:
		o.add_item(Kit.t("scenario.kind." + k))
	o.item_selected.connect(func(i: int) -> void:
		if i > 0:
			_add(KINDS[i - 1])
		o.select(0))
	add_child(o)
	var limit := CheckBox.new()
	limit.text = Kit.t("scenario.within")
	limit.button_pressed = moment.get("within") != null
	var most := NumberField.new()
	most.min_value = 1
	most.max_value = 1200
	most.value = int(moment.get("within", 24))
	most.suffix = Kit.t("unit.field.months")
	var set_limit := func() -> void:
		moment.erase("within")
		most.editable = limit.button_pressed
		if limit.button_pressed:
			moment.within = int(most.value)
	limit.toggled.connect(func(_x: bool) -> void: set_limit.call())
	most.value_changed.connect(func(_x: float) -> void: set_limit.call())
	set_limit.call()
	add_child(Kit.row([limit, most]))
	add_child(Kit.row([Kit.button(Kit.t("scenario.keep"), _keep, true), Kit.button(Kit.t("ui.cancel"), func() -> void: closed.emit())]))
	_show()

func _keep() -> void:
	if moment.get("after") == null and moment.get("when", []).is_empty():
		Game.notice.emit(I18n.error("say when this happens: a date, a number of months or a condition"), true)
		return
	if index >= 0:
		Draft.now.timeline[index] = moment
	else:
		Draft.now.timeline.append(moment)
		Draft.into = Draft.now.timeline.size() - 1
	Draft.touch()
	closed.emit()

func _add(kind: String) -> void:
	var me: String = Draft.now.country if Draft.now.country != null else "USA"
	if not moment.has("when"):
		moment.when = []
	match kind:
		"figure": moment.when.append({"figure": "approval", "below": 0.3, "of": me})
		"event": moment.when.append({"event": "peace"})
		"war": moment.when.append({"war": ["RUS", "UKR"], "on": true})
		"alive": moment.when.append({"alive": me, "on": false})
		"regime": moment.when.append({"regime": "democratic", "of": me, "on": true})
	_show()

func _show() -> void:
	Kit.clear(_list)
	for c in moment.get("when", []):
		var box := Kit.col(6)
		var gone := Kit.cross(func() -> void:
			moment.when.erase(c)
			_show())
		Cards.skip(gone)
		box.add_child(Kit.row([Kit.wide(Kit.para(Draft.condition(c), 15, Look.TEXT, Look.ui_medium)), gone]))
		_fields(box, c)
		_list.add_child(Kit.card(box))

func _fields(box: VBoxContainer, c: Dictionary) -> void:
	var say: Label = box.get_child(0).get_child(0)
	var tell := func() -> void: say.text = Draft.condition(c)
	var whom := func(one: bool, key: String, of: Variant, put: Callable) -> void:
		box.add_child(Kit.text(Kit.t("scenario.field." + key), 14, Look.TEXT_DIM))
		var p := AimPicker.create(of, one, Kit.t("god.target.world") if key == "of" and c.has("event") else "")
		p.changed.connect(func(v: Variant) -> void:
			put.call(v)
			tell.call())
		box.add_child(p)
	if c.has("figure"):
		var pick := _options(Draft.figures, Draft.figures.map(Draft.figure), str(c.figure))
		var side := _options(["above", "below"], [Kit.t("scenario.above"), Kit.t("scenario.below")], "above" if c.has("above") else "below")
		var n := NumberField.new()
		n.allow_greater = true
		n.allow_lesser = true
		n.custom_minimum_size.x = 150
		var scale := func() -> float: return 100.0 if Draft.share(str(c.figure)) else float(GodLab.SCALE.get(str(c.figure), 1.0))
		var read := func() -> void:
			n.step = 0.1 if Draft.share(str(c.figure)) else 1.0
			n.max_value = 100.0 if Draft.share(str(c.figure)) else 1e15
			n.suffix = "%" if Draft.share(str(c.figure)) else ""
			n.set_value_no_signal(float(c.get("above", c.get("below", 0.0))) * scale.call())
		read.call()
		n.value_changed.connect(func(v: float) -> void:
			c["above" if c.has("above") else "below"] = v / scale.call()
			tell.call())
		pick.item_selected.connect(func(i: int) -> void:
			c.figure = Draft.figures[i]
			read.call()
			tell.call())
		side.item_selected.connect(func(i: int) -> void:
			var v: float = c.get("above", c.get("below", 0.0))
			c.erase("above")
			c.erase("below")
			c[["above", "below"][i]] = v
			tell.call())
		box.add_child(Kit.row([Kit.wide(pick), side, n]))
		whom.call(false, "of", c.get("of"), func(v: Variant) -> void: c.of = v)
	elif c.has("event"):
		_events(box, c, tell)
		whom.call(false, "of", c.get("of"), func(v: Variant) -> void:
			if v == null:
				c.erase("of")
			else:
				c.of = v)
	elif c.has("war"):
		_onoff(box, c, "scenario.war_on", "scenario.war_off", tell)
		for i in 2:
			whom.call(true, "side", c.war[i], func(v: Variant) -> void:
				if v != null:
					c.war[i] = v)
	elif c.has("alive"):
		_onoff(box, c, "scenario.alive_on", "scenario.alive_off", tell)
		whom.call(true, "state", c.alive, func(v: Variant) -> void:
			if v != null:
				c.alive = v)
	else:
		_onoff(box, c, "scenario.regime_on", "scenario.regime_off", tell)
		var pick := _options(Draft.regimes, Draft.regimes.map(Draft.regime), str(c.regime))
		pick.item_selected.connect(func(i: int) -> void:
			c.regime = Draft.regimes[i]
			tell.call())
		box.add_child(pick)
		whom.call(false, "of", c.get("of"), func(v: Variant) -> void: c.of = v)

func _options(ids: Array, names: Array, now: String) -> OptionButton:
	var o := OptionButton.new()
	o.fit_to_longest_item = false
	o.clip_text = true
	for i in ids.size():
		o.add_item(str(names[i]))
		if ids[i] == now:
			o.select(i)
	return o

func _onoff(box: VBoxContainer, c: Dictionary, yes: String, no: String, tell: Callable) -> void:
	var o := _options(["yes", "no"], [Kit.t(yes), Kit.t(no)], "yes" if c.get("on") != false else "no")
	o.item_selected.connect(func(i: int) -> void:
		c.on = i == 0
		tell.call())
	box.add_child(o)

func _events(box: VBoxContainer, c: Dictionary, tell: Callable) -> void:
	var find := LineEdit.new()
	find.placeholder_text = Kit.t("scenario.find_event")
	var list := ItemList.new()
	list.custom_minimum_size.y = 130
	list.visible = false
	var shown: Array = []
	find.text_changed.connect(func(q: String) -> void:
		list.clear()
		shown.clear()
		for k: String in I18n.event_keys():
			var n := Draft.event(k)
			if shown.size() < 60 and q.strip_edges() != "" and n.to_lower().contains(q.to_lower()):
				shown.append(k)
				list.add_item(n)
		list.visible = not shown.is_empty())
	list.item_selected.connect(func(i: int) -> void:
		c.event = shown[i]
		list.visible = false
		tell.call())
	box.add_child(find)
	box.add_child(list)
