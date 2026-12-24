extends Control

signal closed

const Chart := preload("res://ui/crisis/chart.gd")
const Dial := preload("res://ui/crisis/dial.gd")
const Odds := preload("res://ui/crisis/odds.gd")
const TOP := 78.0
const LEFT := 336.0
const RIGHT := 372.0
const LEANS := {"force": Look.RED, "talk": Look.BLUE, "open": Look.GREEN, "hide": Look.TEXT_DIM, "wait": Look.AMBER}

var crisis := {}
var _title := Kit.text("", 23, Look.IVORY, Look.caps_bold)
var _phase := Kit.text("", 16, Look.BRASS, Look.caps)
var _left := Kit.text("", 25, Look.IVORY, Look.condensed_bold)
var _passed := Kit.text("", 14, Look.IVORY_DIM)
var _dial := Dial.new()
var _feed := Kit.col(9)
var _chart := Chart.new()
var _gauges := HBoxContainer.new()
var _center := Kit.col(10)
var _side := Kit.col(10)
var _tools := HBoxContainer.new()
var _talking := ""
var _seen := {}
var _busy := false

func _ready() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_STOP
	var desk := ColorRect.new()
	desk.color = Look.DESK_DEEP
	desk.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(desk)
	_build_sheet()
	_build_side(true)
	_build_side(false)
	_build_top()
	get_viewport().disable_3d = true
	for m in get_tree().get_nodes_in_group("map"):
		m.process_mode = Node.PROCESS_MODE_DISABLED

func _exit_tree() -> void:
	get_viewport().disable_3d = false
	for m in get_tree().get_nodes_in_group("map"):
		m.process_mode = Node.PROCESS_MODE_INHERIT

func _build_top() -> void:
	var p := PanelContainer.new()
	p.set_anchors_and_offsets_preset(Control.PRESET_TOP_WIDE)
	p.custom_minimum_size.y = TOP
	var s := StyleBoxTexture.new()
	s.texture = load("res://assets/ui/band.png")
	s.axis_stretch_horizontal = StyleBoxTexture.AXIS_STRETCH_MODE_TILE
	s.texture_margin_bottom = 8
	s.content_margin_left = 18
	s.content_margin_right = 14
	s.content_margin_bottom = 7
	p.add_theme_stylebox_override("panel", s)
	var names := Kit.col(-2)
	names.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	for l: Label in [_title, _phase]:
		l.clip_text = true
		l.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		names.add_child(l)
	var clock := Kit.col(-3)
	clock.size_flags_horizontal = Control.SIZE_SHRINK_END
	clock.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	for l: Label in [_left, _passed]:
		l.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
		clock.add_child(l)
	_tools.add_theme_constant_override("separation", 6)
	_tools.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var back := Kit.button(Kit.t("ui.crisis.back"), func() -> void: closed.emit())
	Look.dress(back, "night")
	back.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	p.add_child(Kit.row([names, _tools, clock, _dial, back], 14))
	add_child(p)

func _build_side(left: bool) -> void:
	var p := PanelContainer.new()
	p.set_anchors_and_offsets_preset(Control.PRESET_LEFT_WIDE if left else Control.PRESET_RIGHT_WIDE)
	p.offset_top = TOP
	if left:
		p.offset_right = LEFT
	else:
		p.offset_left = -RIGHT
	var s := StyleBoxTexture.new()
	s.texture = load("res://assets/ui/drawer.png")
	s.texture_margin_right = 10
	s.axis_stretch_horizontal = StyleBoxTexture.AXIS_STRETCH_MODE_TILE
	s.axis_stretch_vertical = StyleBoxTexture.AXIS_STRETCH_MODE_TILE
	s.content_margin_left = 18
	s.content_margin_right = 14
	s.content_margin_top = 14
	s.content_margin_bottom = 12
	p.add_theme_stylebox_override("panel", s)
	if left:
		var c := Kit.col(10)
		c.add_child(Kit.heading(Kit.t("ui.crisis.cables")))
		c.add_child(Kit.scroll(_feed))
		p.add_child(c)
	else:
		p.add_child(Kit.scroll(_side))
	add_child(p)

func _build_sheet() -> void:
	var p := PanelContainer.new()
	p.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	p.offset_top = TOP + 8
	p.offset_left = LEFT + 8
	p.offset_right = -RIGHT - 8
	p.offset_bottom = -8
	p.add_theme_stylebox_override("panel", Look.plate("sheet", 20, 18, 44))
	var c := Kit.col(10)
	_chart.custom_minimum_size.y = 226
	c.add_child(_chart)
	_gauges.add_theme_constant_override("separation", 18)
	c.add_child(_gauges)
	c.add_child(Kit.line())
	c.add_child(Kit.scroll(_center))
	p.add_child(c)
	add_child(p)

func start() -> void:
	await _load()

func _load() -> void:
	var r: Dictionary = await Net.ask("crisis.current", {"country": Game.me()})
	if not is_inside_tree():
		return
	if not r.ok:
		Game.notice.emit(r.error, true)
		return
	var x: Variant = r.result.get("open")
	var over := false
	if x == null:
		x = r.result.get("last")
		over = true
		if x == null:
			closed.emit()
			return
	crisis = x
	_show(over)

func _act(action: String, params := {}) -> void:
	if _busy:
		return
	_busy = true
	var r: Dictionary = await Game.act("crisis." + action, params)
	_busy = false
	if is_inside_tree() and r.ok:
		await _load()

func _show(over: bool) -> void:
	_title.text = crisis.title
	_phase.text = crisis.phase_name
	var rest := maxf(float(crisis.due) - float(crisis.hour), 0.0)
	_left.text = Kit.t("ui.crisis.over") if over else Kit.t("ui.crisis.left", {"n": I18n.num(rest, 0)})
	_passed.text = Kit.t("ui.crisis.passed", {"n": I18n.num(crisis.hour, 0)})
	_dial.turn(0.0 if over else rest, float(crisis.due) - float(crisis.opened))
	var tension := 0.5
	for g in crisis.gauges:
		if g.id == "tension":
			tension = g.value
	_chart.point(str(crisis.place), Game.defs.countries[int(crisis.country)].iso3, Game.defs.countries[int(crisis.foe.id)].iso3 if crisis.foe != null else "", tension)
	_show_tools(over)
	_show_gauges()
	_show_feed()
	_show_center(over)
	_show_side(over)

func _show_tools(over: bool) -> void:
	Kit.clear(_tools)
	if over or not Game.can_act():
		return
	var set: Array = [["wait", {"hours": 6}, Kit.t("ui.crisis.wait"), null]]
	if crisis.stall != null:
		set.append(["stall", {}, Kit.t("ui.crisis.stall"), crisis.stall])
	if crisis.bluff != null:
		set.append(["bluff", {}, Kit.t("ui.crisis.bluff"), crisis.bluff])
	if crisis.can_channel:
		set.append(["channel", {}, Kit.t("ui.crisis.channel"), null])
	set.append(["delegate", {}, Kit.t("ui.crisis.delegate"), null])
	for x: Array in set:
		var b := Kit.button(x[2] + ("  " + I18n.percent(x[3], 0) if x[3] != null else ""), func() -> void: _act(x[0], x[1]))
		Look.dress(b, "night")
		b.tooltip_text = Game.action_text("crisis." + x[0], true)
		b.focus_mode = Control.FOCUS_NONE
		_tools.add_child(b)

func _figure(x: Dictionary) -> Dictionary:
	return x.merged({"role": x.get("calling", "")}, true)

func _show_gauges() -> void:
	Kit.clear(_gauges)
	for g in crisis.gauges:
		var good: bool = g.id in ["edge", "trust", "intel"]
		var v := float(g.value)
		var tone: Color = Look.BLUE if g.id in ["intel", "public"] else (Look.GREEN if (v > 0.5) == good else Look.RED)
		var move := v - float(g.start)
		var top := Kit.row([Kit.wide(Kit.text(g.name, 15, Look.TEXT_DIM)), Kit.text(I18n.percent(v, 0), 17, Look.TEXT, Look.condensed_bold)], 6)
		if absf(move) > 0.015:
			top.add_child(Kit.text(Kit.signed(move * 100.0, false).split(",")[0].split(".")[0], 14, Look.GREEN if (move > 0) == good else Look.RED, Look.condensed_bold))
		var c := Kit.col(2)
		c.add_child(top)
		var b := Kit.bar(v, tone, 9, 60)
		b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		c.add_child(b)
		c.tooltip_text = g.about
		c.mouse_filter = Control.MOUSE_FILTER_PASS
		_gauges.add_child(c)

func _show_feed() -> void:
	Kit.clear(_feed)
	var fresh := 0
	var list: Array = crisis.feed.duplicate()
	list.reverse()
	for i in list.size():
		var f: Dictionary = list[i]
		var tone: Color = {"secret": Look.BLUE, "rumour": Look.AMBER, "setback": Look.RED, "result": Look.GREEN}.get(f.kind, Look.RULE)
		var c := Kit.col(3)
		var head := Kit.row([Kit.text(Kit.t("ui.crisis.hour", {"n": I18n.num(f.hour, 0)}), 14, Look.TEXT, Look.condensed_bold), Kit.wide(Kit.text(f.source_name, 15, tone if f.kind != "report" else Look.TEXT_DIM, Look.caps))], 8)
		if float(f.sure) < 0.995:
			var sure := Kit.text(I18n.percent(f.sure, 0), 13, Look.TEXT_DIM)
			sure.tooltip_text = Kit.t("ui.crisis.sure")
			sure.mouse_filter = Control.MOUSE_FILTER_STOP
			head.add_child(sure)
		c.add_child(head)
		c.add_child(Kit.para(f.text, 16, Look.TEXT, Look.serif))
		var p := PanelContainer.new()
		var s := Look.box(Color(Look.PAPER, 0.62), Color.TRANSPARENT, 0, 10)
		s.border_color = tone
		s.border_width_left = 4
		p.add_theme_stylebox_override("panel", s)
		p.add_child(c)
		_feed.add_child(p)
		var tag := "%d/%s/%s" % [int(crisis.id), f.hour, f.text]
		if not _seen.has(tag):
			_seen[tag] = true
			p.modulate.a = 0.0
			var t := p.create_tween()
			t.tween_interval(0.25 * fresh)
			t.tween_property(p, "modulate:a", 1.0, 0.45)
			fresh += 1

func _show_center(over: bool) -> void:
	Kit.clear(_center)
	if over:
		_show_ending()
		return
	_center.add_child(Kit.para(crisis.phase_text, 18, Look.TEXT, Look.serif))
	var grid := GridContainer.new()
	grid.columns = 2
	grid.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	grid.add_theme_constant_override("h_separation", 10)
	grid.add_theme_constant_override("v_separation", 10)
	for o in crisis.options:
		grid.add_child(_option(o))
	_center.add_child(grid)

func _option(o: Dictionary) -> Control:
	var c := Kit.col(5)
	var blocked: bool = o.blocked != null
	var tag := Kit.text(o.lean_name, 15, LEANS.get(o.lean, Look.TEXT_DIM), Look.caps)
	var head := Kit.para(o.name, 18, Look.TEXT, Look.ui_bold)
	c.add_child(Kit.row([head, tag], 6))
	c.add_child(Kit.para(o.about, 15, Look.TEXT_DIM))
	if not o.sure:
		var odds := Odds.new()
		odds.low = o.low
		odds.high = o.high
		var line := Kit.row([Kit.text(Kit.t("ui.crisis.odds"), 14, Look.TEXT_DIM), odds, Kit.text("%s–%s" % [I18n.num(o.low * 100.0, 0), I18n.percent(o.high, 0)], 15, Look.TEXT, Look.condensed_bold)], 8)
		line.tooltip_text = Kit.t("ui.crisis.odds_tip")
		c.add_child(line)
	for part: Array in [["good", "ui.crisis.if_ok"], ["bad", "ui.crisis.if_fail"]]:
		if o[part[0]].is_empty():
			continue
		var marks := Kit.flow([Kit.text(Kit.t(part[1] if not o.sure else "ui.crisis.effects"), 14, Look.TEXT_DIM)], 7)
		marks.add_theme_constant_override("v_separation", 0)
		for x in o[part[0]]:
			var arrow := "" if int(x.size) == 0 else ("↑" if x.up else "↓").repeat(int(x.size)) + " "
			marks.add_child(Kit.text(arrow + x.name, 14, Look.GREEN if x.good else Look.RED, Look.ui_medium))
		c.add_child(marks)
	var stretch := Control.new()
	stretch.size_flags_vertical = Control.SIZE_EXPAND_FILL
	c.add_child(stretch)
	var price: Array = [Kit.t("ui.crisis.takes", {"n": I18n.num(o.hours, 0)})]
	if o.capital > 0:
		price.append(Kit.t("ui.crisis.capital", {"n": I18n.num(o.capital, 0)}))
	if o.covert > 0:
		price.append(Kit.t("ui.crisis.covert", {"n": I18n.num(o.covert, 0)}))
	if o.money > 0:
		price.append(I18n.money(o.money, crisis.currency))
	var foot := Kit.row([Kit.para(I18n.error(o.blocked) if blocked else " · ".join(price), 14, Look.AMBER if blocked else Look.TEXT_DIM)], 6)
	for a in crisis.advice:
		if a.option == o.id:
			var face := Portrait.of(a, 24)
			face.tooltip_text = "%s: %s" % [a.name, a.text]
			face.mouse_filter = Control.MOUSE_FILTER_STOP
			foot.add_child(face)
	var go := Kit.button(Kit.t("ui.crisis.order"), func() -> void: _act("choose", {"option": o.id}), true)
	go.disabled = blocked or not Game.can_act()
	go.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	foot.add_child(go)
	c.add_child(foot)
	var p := Kit.card(c)
	p.size_flags_vertical = Control.SIZE_EXPAND_FILL
	p.custom_minimum_size.x = 300
	if blocked:
		p.modulate.a = 0.7
	return p

func _show_ending() -> void:
	var e: Dictionary = crisis.ending
	var head := Kit.para(e.title, 26, Look.RED if e.tone == "lost" else Look.TEXT, Look.caps_bold)
	_center.add_child(head)
	_center.add_child(Kit.para(e.text, 19, Look.TEXT, Look.serif))
	_center.add_child(Kit.text(Kit.t("ui.crisis.tone." + str(e.tone)), 16, Look.TEXT_DIM, Look.serif_italic))
	_center.add_child(Kit.heading(Kit.t("ui.crisis.course")))
	for s in crisis.steps:
		_center.add_child(Kit.row([Kit.fixed(Kit.text(Kit.t("ui.crisis.hour", {"n": I18n.num(s.hour, 0)}), 15, Look.TEXT_DIM), 70), Kit.wide(Kit.text(s.name, 16)), Kit.text(Kit.t("ui.crisis.ok" if s.ok else "ui.crisis.fail"), 15, Look.GREEN if s.ok else Look.RED)]))
	if not e.marks.is_empty():
		_center.add_child(Kit.heading(Kit.t("ui.crisis.marks")))
		var box := Kit.flow([], 18)
		for m in e.marks:
			var raw: bool = m.id in ["rel", "capital", "dead"]
			var good: bool = (float(m.value) > 0) != (m.id in ["money", "revolt", "scandal", "strike", "protest", "dead"])
			box.add_child(Kit.stat(m.name, Kit.signed(m.value, not raw), Look.GREEN if good else Look.RED))
		_center.add_child(box)
	var b := Kit.button(Kit.t("ui.crisis.close"), func() -> void: closed.emit(), true)
	b.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	_center.add_child(Kit.gap(4))
	_center.add_child(b)

func _show_side(over: bool) -> void:
	Kit.clear(_side)
	if _talking != "" and not over:
		for x in crisis.cast:
			if x.role == _talking:
				_show_talk(x)
				return
	if not over and not crisis.advice.is_empty():
		_side.add_child(Kit.heading(Kit.t("ui.crisis.advisers")))
		for a in crisis.advice:
			var c := Kit.col(1)
			c.add_child(Kit.entity(str(a.ref), a.name, 17))
			c.add_child(Kit.dim(a.office, 13))
			c.add_child(Kit.para("„%s”" % a.text if I18n.lang == "pl" else "“%s”" % a.text, 15, Look.TEXT, Look.serif_italic))
			c.add_child(Kit.para("→ " + str(a.option_name), 15, Look.BLUE, Look.ui_bold))
			var face := Portrait.of(a, 48)
			face.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
			_side.add_child(Kit.row([face, c], 10))
	_side.add_child(Kit.heading(Kit.t("ui.crisis.people")))
	for x in crisis.cast:
		var c := Kit.col(0)
		c.add_child(Kit.entity(str(x.ref), x.name, 17) if x.get("ref") != null else Kit.text(x.name, 17, Look.TEXT, Look.ui_bold))
		c.add_child(Kit.dim(x.role_name + (" †" if x.get("dead", false) else ""), 13))
		if x.get("opinion") != null:
			c.add_child(Kit.signed_bar(x.opinion, 90))
		var line := Kit.row([Portrait.of(_figure(x), 40), c], 10)
		if not x.topics.is_empty() and Game.can_act():
			var b := Kit.button(Kit.t("ui.crisis.call"), func() -> void:
				_talking = x.role
				_show_side(false))
			b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
			line.add_child(b)
		_side.add_child(line)

func _show_talk(x: Dictionary) -> void:
	_side.add_child(Kit.link("← " + Kit.t("ui.crisis.to_staff"), func() -> void:
		_talking = ""
		_show_side(false)))
	var who := Kit.col(1)
	who.add_child(Kit.entity(str(x.ref), x.name, 20))
	who.add_child(Kit.para(x.role_name + ("" if not x.foreign else ", " + Game.country_name(int(x.country))), 15, Look.TEXT_DIM))
	if x.opinion != null:
		who.add_child(Kit.signed_bar(x.opinion, 120))
	_side.add_child(Kit.row([Portrait.of(_figure(x), 84), who], 12))
	var said := false
	for w in crisis.words:
		if w.role != x.role:
			continue
		said = true
		var c := Kit.col(3)
		c.add_child(Kit.row([Kit.wide(Kit.text(w.topic_name, 15, Look.BLUE, Look.caps)), Kit.text(Kit.t("ui.crisis.hour", {"n": I18n.num(w.hour, 0)}), 13, Look.TEXT_DIM)]))
		c.add_child(Kit.para(w.text, 17, Look.TEXT, Look.serif))
		var moves := Kit.flow([], 10)
		for m in w.shift:
			if absf(m.value) > 0.004:
				moves.add_child(Kit.text("%s %s" % [m.name, Kit.signed(m.value)], 13, Look.GREEN if (m.value > 0) == (m.id in ["edge", "trust", "intel"]) else Look.RED))
		c.add_child(moves)
		_side.add_child(Kit.card(c))
	if not said:
		_side.add_child(Kit.dim(Kit.t("ui.crisis.line_open"), 15))
	for t in x.topics:
		var b := Kit.button(t.name, func() -> void: _act("talk", {"role": x.role, "topic": t.id}))
		b.alignment = HORIZONTAL_ALIGNMENT_LEFT
		_side.add_child(b)
	if x.person != null and Game.can_act():
		var own := Kit.button(Kit.t("ui.crisis.own_words"), func() -> void: Game.open_panel.emit("talk", {"person": "person:%d" % int(x.person)}))
		own.tooltip_text = Kit.t("ui.crisis.own_words_tip")
		_side.add_child(own)
