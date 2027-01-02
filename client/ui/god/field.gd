class_name GodField
extends RefCounted

static func create(action: String, f: Dictionary, techs: Array, put: Callable) -> Control:
	var box := Kit.col(2)
	var label := Kit.t("param.%s.%s" % [action, f.id])
	var unit := "unit.field." + str(f.get("unit", ""))
	if f.type == "number" and I18n.has(unit) and Kit.t(unit).length() > 7:
		label += ", " + Kit.t(unit)
	if f.type != "flag":
		box.add_child(Kit.text(label + (" " + Kit.t("ui.optional") if f.optional else ""), 14, Look.TEXT_DIM))
	match f.type:
		"number":
			box.add_child(_optional(f, put) if f.optional else _number(f, float(f.value), put))
		"choice":
			var names: Array = f.options.map(func(o: String) -> Array: return [o, Kit.option_text(action, f.id, o)])
			box.add_child(_list(f.id, names, f.value, f.optional, put))
		"good":
			var names: Array = Game.defs.goods.map(func(x: Dictionary) -> Array: return [x.id, I18n.pick(x.name)])
			box.add_child(_list(f.id, _sorted(names), f.value, true, put))
		"tech":
			box.add_child(_list(f.id, _sorted(techs.map(func(x: String) -> Array: return [x, Kit.t("tech.break." + x)])), f.value, true, put))
		"flag":
			var c := CheckBox.new()
			c.text = label
			c.button_pressed = f.value == true
			c.toggled.connect(func(on: bool) -> void: put.call(f.id, on))
			box.add_child(c)
		"country":
			box.add_child(_picker(["country"], f.id, put, f.value))
		"person":
			box.add_child(_picker(["person"], f.id, put, f.value))
		"policy":
			box.add_child(_list(f.id, _sorted(Game.defs.policies.map(func(x: Dictionary) -> Array: return [x.id, x.name_pl if I18n.lang == "pl" else x.name_en])), f.value, true, put))
		_:
			if f.id == "party":
				box.add_child(_picker(["party"], f.id, put, f.value))
			elif f.id == "about" or f.id == "toward":
				box.add_child(_picker(["person", "country", "firm"], f.id, put, f.value))
			else:
				var e := LineEdit.new()
				e.text = str(f.value) if f.value != null else ""
				if f.type == "bloc" and not techs.is_empty():
					var known := OptionButton.new()
					known.fit_to_longest_item = false
					known.clip_text = true
					known.add_item("—")
					for x in techs:
						known.add_item(str(x))
					known.item_selected.connect(func(i: int) -> void:
						if i > 0:
							e.text = str(techs[i - 1])
							put.call(f.id, e.text))
					box.add_child(known)
				e.text_changed.connect(func(s: String) -> void: put.call(f.id, s if s.strip_edges() != "" else null))
				box.add_child(e)
	return box

static func _sorted(names: Array) -> Array:
	names.sort_custom(func(a: Array, b: Array) -> bool: return a[1].naturalnocasecmp_to(b[1]) < 0)
	return names

static func _picker(kinds: Array, id: String, put: Callable, now: Variant = null) -> Control:
	var p := EntityPicker.create(kinds, -1)
	p.start = GodPlan.target_text(str(now)) if now != null else ""
	p.picked.connect(func(e: Dictionary) -> void: put.call(id, e.get("id")))
	return p

static func _list(id: String, names: Array, value: Variant, empty: bool, put: Callable) -> OptionButton:
	var o := OptionButton.new()
	o.fit_to_longest_item = false
	o.clip_text = true
	if empty:
		o.add_item("—")
	var shift := 1 if empty else 0
	for i in names.size():
		o.add_item(names[i][1])
		if names[i][0] == value:
			o.select(i + shift)
	o.item_selected.connect(func(i: int) -> void: put.call(id, names[i - shift][0] if i >= shift else null))
	return o

static func _optional(f: Dictionary, put: Callable) -> Control:
	var on := CheckBox.new()
	on.text = Kit.t("god.own_value")
	var box := Kit.col(2)
	box.add_child(on)
	on.toggled.connect(func(yes: bool) -> void:
		while box.get_child_count() > 1:
			var c := box.get_child(1)
			box.remove_child(c)
			c.queue_free()
		if yes:
			var middle: float = sqrt(maxf(f.min, 0.001) * f.max) if f.min >= 0 else 0.0
			middle = clampf(snappedf(middle, 0.001), f.min, f.max) if f.value == null else float(f.value)
			put.call(f.id, middle)
			box.add_child(_number(f, middle, put))
		else:
			put.call(f.id, null))
	if f.value != null:
		on.button_pressed = true
	return box

static func _number(f: Dictionary, value: float, put: Callable) -> Control:
	var k := 100.0 if f.unit == "share" else 1.0
	var lo: float = f.min * k
	var hi: float = f.max * k
	var s := NumberField.new()
	s.min_value = lo
	s.max_value = hi
	var span := hi - lo
	s.step = 1.0 if f.unit in ["months", "people", "warheads", "count", "points", "years"] else (0.1 if span <= 600.0 else 1.0) if k > 1.0 or span > 12.0 else 0.05
	var unit := "unit.field." + str(f.unit)
	s.suffix = "%" if k > 1.0 else (Kit.t(unit) if I18n.has(unit) and Kit.t(unit).length() <= 7 else "")
	s.custom_minimum_size.x = 150
	s.value = value * k
	s.value_changed.connect(func(v: float) -> void: put.call(f.id, v / k))
	var steep := lo >= 0.0 and hi > 300.0
	var bar := HSlider.new()
	bar.scrollable = false
	var top := log(1.0 + hi - lo)
	var to_bar := func(v: float) -> float: return log(1.0 + v - lo) / top if steep else v
	bar.min_value = 0.0 if steep else lo
	bar.max_value = 1.0 if steep else hi
	bar.step = 0.002 if steep else s.step
	bar.value = to_bar.call(s.value)
	bar.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	bar.value_changed.connect(func(v: float) -> void: s.value = exp(v * top) - 1.0 + lo if steep else v)
	s.value_changed.connect(func(v: float) -> void: bar.set_value_no_signal(to_bar.call(v)))
	return Kit.row([Kit.wide(bar), s])
