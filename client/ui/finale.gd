class_name Finale
extends VBoxContainer

signal stay
signal leave

func _ready() -> void:
	add_theme_constant_override("separation", 12)
	var me := Game.me()
	var a: Dictionary = await Net.ask("politics.assessment", {"country": me})
	var e: Dictionary = await Net.ask("world.events", {"country": me, "min": 50, "limit": 400})
	if not is_inside_tree():
		return
	if not a.ok:
		add_child(_ink(a.error, 18, Look.serif))
		return
	var g: Dictionary = a.result
	var months := int(g.months)
	var head := _ink(Kit.t("finale.title"), 44, Look.serif_bold)
	head.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	add_child(head)
	var sub := _ink("%s · %s – %s" % [Game.country_name(me), I18n.date(Game.date() - months), I18n.date(Game.date())], 16, Look.serif_italic)
	sub.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	add_child(sub)
	add_child(_rule(3))
	var score := Kit.fixed(Kit.text(I18n.num(g.score, 0), 92, Look.score((g.score - 50) / 40.0), Look.serif_bold), 170)
	add_child(Kit.row([score, _ink(g.verdict, 17, Look.serif)], 22))
	if g.edited:
		add_child(_ink(Kit.t("ui.edited"), 14, Look.serif_italic))
	add_child(_rule(1))
	var left := Kit.col(9)
	left.add_child(_ink(Kit.t("finale.grades"), 19, Look.caps_bold))
	for x in g.grades:
		var box := Kit.col(1)
		box.add_child(Kit.row([Kit.wide(_ink(str(x.name).left(1).to_upper() + str(x.name).substr(1), 16, Look.serif_bold)), Kit.bar(x.value / 100.0, Look.GREEN if x.value >= 55 else Look.RED if x.value < 45 else Look.AMBER, 9, 130), Kit.number(I18n.num(x.value, 0), Look.INK)]))
		box.add_child(_ink(x.text, 14, Look.serif_italic))
		left.add_child(box)
	var right := Kit.col(8)
	right.add_child(_ink(Kit.t("finale.events"), 19, Look.caps_bold))
	var list: Array = e.result if e.ok else []
	list = list.filter(func(x: Dictionary) -> bool: return int(x.date) >= Game.date() - months)
	list.sort_custom(func(x: Dictionary, y: Dictionary) -> bool: return x.importance > y.importance)
	list = list.slice(0, 9)
	list.sort_custom(func(x: Dictionary, y: Dictionary) -> bool: return x.date < y.date)
	if list.is_empty():
		right.add_child(_ink(Kit.t("finale.quiet"), 15, Look.serif_italic))
	for x in list:
		right.add_child(Kit.row([Kit.fixed(Kit.text(I18n.date(int(x.date)), 14, Look.INK, Look.serif_italic), 118), _ink(x.title, 15, Look.serif)], 8))
	var body := Kit.col(18)
	body.add_child(Kit.row([Kit.wide(left), Kit.wide(right)], 34))
	body.add_child(_rule(1))
	body.add_child(_ink(Kit.t("finale.charts"), 19, Look.caps_bold))
	var reign := Reign.new()
	var taken := {}
	for x: Dictionary in list:
		if not taken.has(int(x.date)):
			taken[int(x.date)] = {"date": int(x.date), "sign": RecordPage.sign_for(str(x.key))}
	reign.marks = taken.values()
	body.add_child(Kit.card(reign, Look.NIGHT))
	add_child(Kit.scroll(body))
	add_child(_rule(1))
	var foot := Kit.row([Kit.fill(), Kit.button(Kit.t("finale.stay"), func() -> void: stay.emit()), Kit.button(Kit.t("finale.leave"), func() -> void: leave.emit(), true)], 10)
	add_child(foot)

func _ink(s: String, size: int, font: Font) -> Label:
	return Kit.para(s, size, Look.INK, font)

func _rule(h: int) -> Control:
	var r := ColorRect.new()
	r.color = Look.INK
	r.custom_minimum_size.y = h
	return r
