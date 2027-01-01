class_name TasksPage
extends RefCounted

static func fill(p: PanelBase) -> void:
	if Game.mode() != "play":
		p.add(Poster.note(Kit.t("guide.tasks.play")))
		return
	var d: Variant = await p.get_data("guide.tasks", {"lang": I18n.lang})
	if d == null:
		return
	var open: Array = d.tasks.filter(func(x: Dictionary) -> bool: return x.done == null)
	var done: Array = d.tasks.filter(func(x: Dictionary) -> bool: return x.done != null)
	p.add(Cards.skip(Poster.lead("%d / %d" % [done.size(), d.tasks.size()], Kit.t("guide.tasks.lead"))))
	p.add(Cards.skip(Kit.para(Kit.t("guide.tasks.about"), 15, Look.TEXT_DIM)))
	for x: Dictionary in open:
		p.section(str(x.title))
		_task(p, x, d.money)
	if open.is_empty():
		p.add(Cards.skip(Kit.para(Kit.t("guide.tasks.all"), 16)))
	if not done.is_empty():
		p.section(Kit.t("guide.tasks.done"))
		for x: Dictionary in done:
			p.add(Cards.skip(Kit.row([Sign.of("stamp", 18, Look.GREEN), Kit.wide(Kit.para(str(x.title), 15)), Kit.text(I18n.date(int(x.done)), 13, Look.TEXT_DIM)], 10)))
	p.add(Kit.rule())
	var on := CheckButton.new()
	on.text = Kit.t("guide.tasks.desk")
	on.button_pressed = Guided.on()
	on.toggled.connect(func(v: bool) -> void: Guided.turn(v))
	p.add(Cards.skip(on))

static func _task(p: PanelBase, x: Dictionary, money: Dictionary) -> void:
	p.add(Cards.skip(Kit.para(str(x.about), 15)))
	if x.holds != null:
		p.add(Cards.skip(Kit.row([Sign.of("plus" if x.holds else "minus", 14, Look.GREEN if x.holds else Look.fill(Look.RED)), Kit.wide(Kit.para(Kit.t("guide.tasks.holds" if x.holds else "guide.tasks.slips"), 15))], 10)))
	if not x.facts.is_empty():
		p.add(Poster.facts(x.facts.map(func(f: Dictionary) -> Control: return Poster.fact(CardBody.show(float(f.value), str(f.unit), money), str(f.name), str(f.topic))), 4))
	p.add(Cards.skip(Kit.para(str(x.how), 15, Look.TEXT_DIM)))
	p.add(_row("guide.tasks.look", x.look.map(func(t: Dictionary) -> Control: return Cards.skip(Kit.button(Kit.t("tab." + str(t.tab)), func() -> void: Game.open_panel.emit(str(t.panel), {"tab": str(t.tab)}))))))
	if not x["do"].is_empty():
		p.add(_row("guide.tasks.act", x["do"].map(func(l: Dictionary) -> Control: return _lever(l))))

static func _row(key: String, list: Array) -> Control:
	var words := Kit.text(Kit.t(key), 14, Look.TEXT_DIM)
	words.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return Kit.row([Poster.hold(Cards.skip(words), 110), Kit.wide(Kit.flow(list, 8))], 10)

static func _lever(l: Dictionary) -> Control:
	return Cards.attach(Kit.button(str(l.text), func() -> void: CardBody.pull(l)), str(l.topic), "", l.get("params", {}) if l.has("action") else {})
