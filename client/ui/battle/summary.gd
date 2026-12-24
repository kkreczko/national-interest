extends Control

signal leave
signal look

const GEAR := ["tanks", "ifv", "guns", "rockets", "sam", "drones", "trucks", "engineering"]

static func create(x: Dictionary, mine: int, left: int, field: bool) -> Control:
	var s: Control = load("res://ui/battle/summary.gd").new()
	s._build(x, mine, left, field)
	return s

func _build(x: Dictionary, mine: int, left: int, field: bool) -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	var shade := ColorRect.new()
	shade.color = Color(Look.NIGHT, 0.5)
	shade.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(shade)
	var center := CenterContainer.new()
	center.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(center)
	var p := PanelContainer.new()
	p.custom_minimum_size.x = 720
	center.add_child(p)
	var c := Kit.col(10)
	p.add_child(c)
	var v: Variant = x.verdict
	var title := Kit.t("ui.battle.goes_on")
	var ink := Look.TEXT
	if v != null:
		title = Kit.t("ui.battle.won_by", {"who": Game.country_name(int(v.country))})
		if mine >= 0:
			title = Kit.t("ui.battle.victory" if int(v.winner) == mine else "ui.battle.defeat")
			ink = Look.GREEN if int(v.winner) == mine else Look.RED
	var head := Kit.text(title, 34, ink, Look.caps_bold)
	head.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	c.add_child(head)
	var under: String = x.name
	if v != null:
		under += " · " + str(v.text)
	var sub := Kit.para(under, 18, Look.TEXT_DIM, Look.serif_italic)
	sub.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	c.add_child(sub)
	c.add_child(Kit.line())
	var a := left
	var b := 1 - left
	var g := GridContainer.new()
	g.columns = 3
	g.add_theme_constant_override("h_separation", 16)
	g.add_theme_constant_override("v_separation", 6)
	g.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	c.add_child(g)
	for i in 3:
		if i == 1:
			g.add_child(Kit.fixed(Kit.text("", 14), 170))
			continue
		var k := a if i == 0 else b
		var name := Kit.text(Game.country_name(int(x.lead[k])), 19, Look.TEXT, Look.ui_bold)
		var items: Array = [Panels.swatch(int(x.lead[k]), 30), name]
		if i == 0:
			items = [Kit.fill()] + items
		var r := Kit.row(items, 9)
		g.add_child(r)
	_line(g, "ui.battle.commander", _chief(x, a), _chief(x, b))
	_line(g, "ui.battle.side", Kit.t("ui.battle.attacker" if a == int(x.attacker) else "ui.battle.defender"), Kit.t("ui.battle.attacker" if b == int(x.attacker) else "ui.battle.defender"))
	_line(g, "ui.battle.sent_in", I18n.num(x.men[a]), I18n.num(x.men[b]))
	_line(g, "ui.battle.losses", _lost(x, a), _lost(x, b), Look.RED)
	var titled := false
	for i in GEAR.size():
		var k: String = GEAR[i]
		var one := float(x.gear_lost[a].get(k, 0.0))
		var two := float(x.gear_lost[b].get(k, 0.0))
		if (one >= 1.0 or two >= 1.0) and k != "drones":
			if not titled:
				titled = true
				for j in 3:
					var l := Kit.text(Kit.t("ui.battle.gear_lost") if j == 1 else "", 15, Look.TEXT, Look.ui_bold)
					l.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
					g.add_child(l)
			_line(g, "gear." + k, I18n.num(one), I18n.num(two))
	c.add_child(Kit.line())
	var facts := Kit.flow([], 30)
	facts.alignment = FlowContainer.ALIGNMENT_CENTER
	facts.add_child(Kit.stat(Kit.t("ui.battle.lasted"), Kit.t("ui.battle.days", {"n": I18n.num(float(x.hour) / 24.0, 0 if x.hour >= 72 else 1)})))
	var km := float(v.km) if v != null else float(x.front_km)
	facts.add_child(Kit.stat(Kit.t("ui.battle.ground"), I18n.num(km, 1) + " km", Look.TEXT, Kit.t("ui.battle.ground_tip")))
	if float(x.civilian) >= 1.0:
		facts.add_child(Kit.stat(Kit.t("ui.military.civilian_dead"), I18n.num(x.civilian), Look.RED))
	c.add_child(facts)
	if v == null and mine < 0 and Game.mode() == "play":
		c.add_child(Kit.dim(Kit.t("ui.battle.foreign"), 15))
	if v != null and not v.factors.is_empty():
		c.add_child(Kit.text(Kit.t("ui.battle.factors", {"who": Game.country_name(int(x.lead[int(x.attacker)]))}), 16, Look.TEXT, Look.ui_bold))
		var list: Array = v.factors.duplicate()
		list.sort_custom(func(m: Dictionary, n: Dictionary) -> bool: return absf(m.value) > absf(n.value))
		var pair := GridContainer.new()
		pair.columns = 2
		pair.add_theme_constant_override("h_separation", 26)
		for f: Dictionary in list.slice(0, 6):
			pair.add_child(Kit.row([Kit.wide(Kit.text(str(f.text), 15)), Kit.signed_bar(float(f.value) * 0.6, 100)]))
		c.add_child(pair)
	var foot := Kit.row([Kit.fill()], 10)
	if field:
		foot.add_child(Kit.button(Kit.t("ui.battle.look"), func() -> void: look.emit()))
	foot.add_child(Kit.button(Kit.t("ui.battle.back"), func() -> void: leave.emit(), true))
	foot.add_child(Kit.fill())
	c.add_child(foot)

func _lost(x: Dictionary, k: int) -> String:
	return "%s (%s)" % [I18n.num(x.losses[k]), I18n.percent(float(x.losses[k]) / maxf(float(x.men[k]), 1.0), 0)]

func _chief(x: Dictionary, k: int) -> String:
	return str(x.commanders[k]) if x.commanders[k] != null else "–"

func _line(g: GridContainer, key: String, one: String, two: String, ink := Look.TEXT) -> void:
	for i in 3:
		var l := Kit.text(one if i == 0 else Kit.t(key) if i == 1 else two, 14 if i == 1 else 17, Look.TEXT_DIM if i == 1 else ink, null if i == 1 else Look.condensed_bold)
		l.horizontal_alignment = [HORIZONTAL_ALIGNMENT_RIGHT, HORIZONTAL_ALIGNMENT_CENTER, HORIZONTAL_ALIGNMENT_LEFT][i]
		if i != 1:
			l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			l.custom_minimum_size.x = 220
			l.clip_text = true
			l.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		g.add_child(l)
