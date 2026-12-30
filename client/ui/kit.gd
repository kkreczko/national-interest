class_name Kit
extends RefCounted

static func text(s: String, size := 16, color := Look.TEXT, font: Font = null) -> Label:
	var l := Label.new()
	l.text = s
	l.add_theme_font_size_override("font_size", Look.sized(size))
	l.add_theme_color_override("font_color", color)
	if font:
		l.add_theme_font_override("font", font)
	return l

static func para(s: String, size := 16, color := Look.TEXT, font: Font = null) -> Label:
	var l := text(s, size, color, font)
	l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	return l

static func heading(s: String, topic := "") -> Label:
	var l := text(s, Look.scale("heading", 22), Look.TEXT, Look.caps_bold)
	l.set_meta("heading", true)
	Cards.attach(l, topic)
	l.add_theme_constant_override("line_spacing", 0)
	return l

static func dim(s: String, size := 14) -> Label:
	return para(s, size, Look.TEXT_DIM)

static func number(s: String, color := Look.TEXT, size := 16, topic := "", subject := "") -> Label:
	var l := text(s, size, color, Look.condensed_bold)
	l.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	Cards.attach(l, topic, subject)
	return l

static func button(s: String, f: Callable, primary := false) -> Button:
	var b := Button.new()
	b.text = s
	b.pressed.connect(f)
	if primary:
		Look.dress(b, "primary")
	return b

static func link(s: String, f: Callable, size := 16) -> Button:
	var b := Button.new()
	b.text = s
	b.flat = true
	b.alignment = HORIZONTAL_ALIGNMENT_LEFT
	b.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	b.add_theme_font_size_override("font_size", Look.sized(size))
	b.add_theme_color_override("font_color", Look.BLUE)
	b.add_theme_color_override("font_hover_color", Look.HOT)
	b.add_theme_color_override("font_pressed_color", Look.HOT)
	b.add_theme_color_override("font_focus_color", Look.BLUE)
	for st in ["normal", "hover", "pressed", "disabled", "hover_pressed"]:
		b.add_theme_stylebox_override(st, Look.thread(st))
	b.pressed.connect(f)
	return b

static func entity(id: String, name: String, size := 16) -> Button:
	var b := link(name, func() -> void: Game.open_panel.emit("entity", {"id": id}), size)
	Cards.attach(b, id)
	return b

static func term(s: String, topic: String, size := 15, color := Look.TEXT, font: Font = null) -> Label:
	var l := text(s, size, color, font)
	Cards.attach(l, topic)
	return l

static func col(gap := 8) -> VBoxContainer:
	var c := VBoxContainer.new()
	c.add_theme_constant_override("separation", gap)
	c.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	return c

static func row(items: Array = [], gap := 10) -> HBoxContainer:
	var c := HBoxContainer.new()
	c.add_theme_constant_override("separation", gap)
	c.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for i in items:
		c.add_child(i)
	return c

static func flow(items: Array = [], gap := 8) -> HFlowContainer:
	var c := HFlowContainer.new()
	c.add_theme_constant_override("h_separation", gap)
	c.add_theme_constant_override("v_separation", gap)
	c.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for i in items:
		c.add_child(i)
	return c

static func fill() -> Control:
	var c := Control.new()
	c.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	return c

static func wide(c: Control, ratio := 1.0) -> Control:
	c.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	c.size_flags_stretch_ratio = ratio
	return c

static func cross(f: Callable) -> Button:
	var b := Button.new()
	b.icon = Look.icon("close")
	b.expand_icon = true
	b.custom_minimum_size = Vector2(34, 34)
	b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	for st in ["normal", "hover", "pressed"]:
		b.add_theme_stylebox_override(st, Look.empty(4))
	b.add_theme_color_override("icon_normal_color", Look.TEXT)
	b.add_theme_color_override("icon_hover_color", Look.HOT)
	b.pressed.connect(f)
	return b

static func title(s: String) -> Label:
	return text(s, Look.scale("title", 29), Look.TEXT, Look.caps_bold)

static func line() -> Control:
	var r := ColorRect.new()
	r.color = Look.RULE
	r.custom_minimum_size.y = 1
	return r

static func rule() -> Control:
	var r := ColorRect.new()
	r.color = Look.TEXT
	r.custom_minimum_size.y = Look.form.section
	return r

static func gap(h := 6) -> Control:
	var c := Control.new()
	c.custom_minimum_size.y = h
	return c

static func scroll(inner: Control) -> ScrollContainer:
	var s := ScrollContainer.new()
	s.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_SHOW_NEVER
	s.size_flags_vertical = Control.SIZE_EXPAND_FILL
	s.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	inner.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var pad := MarginContainer.new()
	pad.add_theme_constant_override("margin_right", 14)
	pad.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	pad.size_flags_vertical = inner.size_flags_vertical
	pad.add_child(inner)
	s.add_child(pad)
	return s

static func fixed(c: Control, width: float) -> Control:
	c.custom_minimum_size.x = width
	if c is Label:
		c.clip_text = true
		c.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	if c is Button:
		c.clip_text = true
	return c

static func told(items: Array, topic: String, subject := "", gap := 10) -> Control:
	return Cards.attach(row(items, gap), topic, subject)

static func on_map(label: String, layer: String) -> Button:
	return Cards.skip(button(label, func() -> void: Game.show_layer(layer)))

static func table(head: Array, rows: Array, ratios: Array = [], topics: Array = [], keys: Array = []) -> GridContainer:
	var g := RuledGrid.new() if Look.form.grid > 0.0 else GridContainer.new()
	g.columns = head.size()
	g.add_theme_constant_override("h_separation", 14)
	g.add_theme_constant_override("v_separation", 5)
	g.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for i in head.size():
		var l := text(str(head[i]), 13, Look.TEXT_DIM)
		var under: Variant = rows[0][i] if not rows.is_empty() and rows[0].size() > i else null
		if i > 0 and not (under is Label and under.horizontal_alignment == HORIZONTAL_ALIGNMENT_LEFT):
			l.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
		if ratios.size() > i and ratios[i] > 0 or ratios.is_empty() and i == 0:
			l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		if topics.size() > i:
			if str(topics[i]).ends_with(".{}") or i == 0 and str(topics[i]) == "":
				Cards.skip(l)
			else:
				Cards.attach(l, str(topics[i]).trim_suffix("/{}"))
		g.add_child(l)
	for n in rows.size():
		var r: Array = rows[n]
		for i in r.size():
			var cell: Control = r[i] if r[i] is Control else (text(str(r[i])) if i == 0 else number(str(r[i])))
			if cell is Label and i == 0:
				cell.clip_text = true
				cell.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
				cell.custom_minimum_size.x = 120
			elif cell is Button and i == 0:
				cell.clip_text = true
				cell.custom_minimum_size.x = 150
				cell.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			if keys.size() > n and topics.size() > i and not cell.has_meta("card") and not cell.has_meta("card_skip"):
				Cards.attach(cell, str(topics[i]).replace("{}", str(keys[n])))
			g.add_child(cell)
	return g

static func bar(value: float, color := Look.BLUE, h := 8, width := 90) -> Control:
	var b := Bar.new()
	b.value = value
	b.color = color
	b.custom_minimum_size = Vector2(width, maxi(h, Look.form.bar))
	b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return b

static func folk(b: Bar) -> Bar:
	b.folk = true
	return b

static func meter(label: String, value: float, color := Look.BLUE, tip := "", topic := "", subject := "") -> Control:
	var r := row([wide(text(label, 15)), bar(value, color, 8, 120), fixed(number(I18n.percent(value, 0)), 46)])
	r.tooltip_text = tip
	Cards.attach(r, topic, subject)
	return r

static func signed_bar(value: float, width := 110, harm := false) -> Control:
	var b := Bar.new()
	b.signed = true
	b.value = value
	b.color = Look.GREEN if (value >= 0) != harm else Look.RED
	b.custom_minimum_size = Vector2(width, maxi(8, Look.form.bar))
	b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return b

static func reasons(list: Array, scale := 1.0, topic := "", harm := false) -> Control:
	var c := col(4)
	scale *= Look.reach(list)
	for x in list:
		if absf(float(x.value)) < 0.0005:
			continue
		var l := para(str(x.text), 15)
		c.add_child(told([l, signed_bar(float(x.value) * scale, 110, harm), fixed(number(signed(float(x.value)), Look.score(-signf(x.value) if harm else signf(x.value))), 48)], topic.replace("{}", str(x.get("key", "")).trim_prefix("why."))))
	return c

static func signed(x: float, percent := true) -> String:
	var v := x * (100.0 if percent else 1.0)
	return ("+" if v >= 0.05 else "") + I18n.num(v, 1)

static func known(v: Variant, f: Callable, short := false) -> String:
	return f.call(v) if v != null else "–" if short else t("ui.first_month")

static func stat(label: String, value: String, color := Look.TEXT, tip := "", topic := "", subject := "") -> Control:
	if value == t("ui.first_month"):
		var late := col(0)
		late.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
		late.add_child(text(value, 15, Look.TEXT_DIM))
		late.add_child(text(label, 13, Look.TEXT_DIM))
		late.mouse_filter = Control.MOUSE_FILTER_PASS
		Cards.attach(late, topic, subject)
		return late
	var c := col(0)
	c.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	c.custom_minimum_size.x = Look.form.stat
	c.add_child(text(value, Look.scale("stat", 22), color, Look.hero))
	c.add_child(text(label, 13, Look.TEXT_DIM))
	c.tooltip_text = tip
	c.mouse_filter = Control.MOUSE_FILTER_PASS
	Cards.attach(c, topic, subject)
	return c

static func card(inner: Control, color := Look.CARD) -> PanelContainer:
	var p := PanelContainer.new()
	p.add_theme_stylebox_override("panel", Look.plate("block", 14, 11) if color == Look.CARD else Look.box(color, Look.EDGE, 0, 12))
	p.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	p.add_child(inner)
	return p

static func clear(n: Node) -> void:
	for c in n.get_children():
		n.remove_child(c)
		c.queue_free()

static func opinion_color(x: float) -> Color:
	return Look.score(x * 1.6)

static func t(key: String, args := {}) -> String:
	return I18n.t(key, args)

static func option_text(action: String, param: String, option: String) -> String:
	var alias: Dictionary = {"kind": "treaty", "terms": "peace", "level": "mobilization", "means": "means", "goal": "goal", "scope": "scope", "demand": "demand", "topic": "topic", "office": "office", "domain": "domain"}
	var short := action.get_slice(".", 1)
	for key in ["choice.%s.%s.%s" % [short, param, option], "choice.%s.%s" % [param, option], "%s.%s" % [alias.get(param, param), option], "metric." + option, "pillar." + option]:
		var s := I18n.t(key)
		if s != key:
			return s
	return option
