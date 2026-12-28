class_name Poster
extends RefCounted

const LABEL := 138.0
const VALUE := 84.0

static func lead(value: String, words: String, way := 0, good := 0, topic := "") -> Control:
	var big := Kit.text(value, Look.scale("lead", 48), Look.TEXT, Look.hero)
	big.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var side := Kit.para(words, 18, Look.TEXT, Look.ui_medium)
	side.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var items: Array = [big]
	if way != 0:
		items.append(Trend.arrow(way, good, 22.0))
	return Cards.attach(Kit.row(items + [side], 16), topic)

static func line(label: String, middle: Control, value := "", topic := "", tone := Look.TEXT) -> Control:
	var l := Kit.para(label, 15)
	l.custom_minimum_size.x = LABEL
	l.size_flags_horizontal = Control.SIZE_FILL
	l.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var r := Kit.row([l, Kit.wide(middle)], 12)
	if value != "":
		var v := Kit.fixed(Kit.number(value, tone, 18), VALUE)
		v.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		r.add_child(v)
	return Cards.attach(r, topic)

static func apart(label: String, middle: Control, value: String, topic: String) -> Control:
	var r := line(label, middle, value)
	Cards.attach(r.get_child(0), topic)
	for i in range(1, r.get_child_count()):
		Cards.skip(r.get_child(i))
	return r

static func note(words: String) -> Control:
	return Cards.skip(Kit.dim(words, 13))

static func fact(value: String, label: String, topic := "") -> Control:
	var c := Kit.col(-1)
	c.add_child(Kit.text(value, 22, Look.TEXT, Look.ui_bold))
	c.add_child(Kit.para(label, 13, Look.TEXT_DIM))
	return Cards.attach(c, topic)

static func facts(list: Array, across := 4) -> Control:
	var g := GridContainer.new()
	g.columns = across
	g.add_theme_constant_override("h_separation", 18)
	g.add_theme_constant_override("v_separation", 14)
	g.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for x in list:
		g.add_child(x)
	return g

static func unit(most: float, across: int) -> float:
	var x := most / across
	var ten := pow(10.0, floorf(log(maxf(x, 1e-9)) / log(10.0)))
	for k: float in [1.0, 2.0, 2.5, 5.0]:
		if k * ten >= x:
			return k * ten
	return ten * 10.0

static func people(thousands: float) -> String:
	return (Kit.t("shell.people.million", {"n": I18n.num(thousands / 1000.0, 1)}) if thousands >= 1000.0 else Kit.t("shell.people.thousand", {"n": I18n.num(thousands, 0 if thousands >= 1.0 else 1)})).replace(" ", "\u00a0")

static func short(thousands: float) -> String:
	return I18n.num(thousands / 1000.0, 1) + " " + Kit.t("unit.million") if absf(thousands) >= 1000.0 else I18n.num(thousands) + " " + Kit.t("shell.thousand")

static func weigh(v: float) -> int:
	return 3 if absf(v) > 0.2 else 2 if absf(v) > 0.06 else 1

static func reason(words: String, v: float, tall := 13.0, least := 0.0005) -> Control:
	if absf(v) < least:
		return null
	var good := v > 0.0
	var signs := Count.of([["plus" if good else "minus", Look.GREEN if good else Look.fill(Look.RED), weigh(v)]], tall, tall + 3.0, 3)
	signs.custom_minimum_size.x = (tall + 3.0) * 3.0
	signs.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	signs.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	var pad := MarginContainer.new()
	pad.add_theme_constant_override("margin_top", 4)
	pad.add_child(signs)
	var said := Kit.para(words, 15)
	said.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	return Kit.row([pad, said], 8)

static func actions(list: Array) -> Control:
	return Kit.flow(list, 8)
