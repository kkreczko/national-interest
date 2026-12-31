class_name Poster
extends RefCounted

const LABEL := 138.0
const VALUE := 84.0
const STEP := 28.0

static func lead(value: String, words: String, way := 0, good := 0, topic := "") -> Control:
	var big := Kit.text(value, Look.scale("lead", 48), Look.TEXT, Look.hero)
	big.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var side := Kit.para(words, 18, Look.TEXT, Look.ui_medium)
	side.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var items: Array = [big]
	if way != 0:
		items.append(Trend.arrow(way, good, 22.0))
	return Cards.attach(Kit.row(items + [side], 16), topic)

static func line(label: String, middle: Control, value := "", topic := "", tone := Look.TEXT, room := VALUE) -> Control:
	var l := Kit.para(capital(label), 15)
	l.custom_minimum_size.x = LABEL
	l.size_flags_horizontal = Control.SIZE_FILL
	l.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var r := Kit.row([l, Kit.wide(middle)], 12)
	if value != "":
		var v := Kit.fixed(Kit.number(value, tone, 18), maxf(room, ceilf(Look.condensed_bold.get_string_size(value, HORIZONTAL_ALIGNMENT_LEFT, -1, Look.sized(18)).x) + 2.0))
		v.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		r.add_child(v)
	return Cards.attach(r, topic)

static func apart(label: String, middle: Control, value: String, topic: String) -> Control:
	var r := line(label, middle, value)
	Cards.attach(r.get_child(0), topic)
	for i in range(1, r.get_child_count()):
		Cards.skip(r.get_child(i))
	return r

static func counted(rows: Array, across: int, say: Callable, per := 1.0, homes := false) -> Array:
	var most: float = rows.reduce(func(n: float, r: Array) -> float: return maxf(n, absf(float(r[3]))), 0.0)
	if most <= 0.0:
		return rows.map(func(r: Array) -> Control: return line(r[0], Control.new(), say.call(float(r[3])), r[4]))
	var one := unit(most, across)
	var step: float = rows.reduce(func(n: float, r: Array) -> float: return maxf(n, ceilf(Sign.wide(str(r[1]), 24.0) * 1.08)), 0.0)
	var out := rows.map(func(r: Array) -> Control: return line(r[0], Count.of([[r[1], r[2], absf(float(r[3])) / one]], 24.0, step), say.call(float(r[3])), r[4]))
	out.append(note(Kit.t("shell.unit.homes" if homes else "shell.unit", {"n": short(one * per) if homes else people(one * per)})))
	return out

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
	if absf(thousands) < 1.0:
		var heads := roundi(thousands * 1000.0)
		return I18n.count("shell.people.heads", heads, {"n": I18n.num(heads)}).replace(" ", "\u00a0")
	return (Kit.t("shell.people.million", {"n": I18n.num(thousands / 1000.0, 1)}) if thousands >= 1000.0 else Kit.t("shell.people.thousand", {"n": I18n.num(thousands, 0)})).replace(" ", "\u00a0")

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

static func marked(name: String, inner: Control, tall := 26.0, color := Look.TEXT) -> Control:
	var s := Sign.of(name, tall, color)
	s.custom_minimum_size.x = maxf(s.custom_minimum_size.x, tall + 6.0)
	var r := Kit.row([s, Kit.wide(inner)], 10)
	if inner.has_meta("card"):
		Cards.attach(r, inner.get_meta("card"))
	return r

static func share(label: String, v: float, color: Color, topic := "", digits := 0) -> Control:
	return line(label, ScaleBar.of([[v, color]], 1.0, [], 14.0), I18n.percent(v, digits), topic)

static func cell(s: String, tone := Look.TEXT) -> Control:
	return Cards.skip(Kit.number(s, tone, 15))

static func level(v: float, color: Color, was := NAN) -> Control:
	return ScaleBar.of([[v, color]], 1.0, [] if is_nan(was) else [was], 14.0)

static func stepper(inner: Control, less: Control, more: Control) -> Control:
	var r := Kit.row([Kit.wide(inner)], 8)
	for b: Control in [less, more]:
		r.add_child(_square(b) if b is Button else Kit.fixed(Control.new(), STEP))
	return r

static func square(sign: String, f: Callable) -> Button:
	var b := _square(Kit.button("", f))
	var mid := CenterContainer.new()
	mid.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	mid.mouse_filter = Control.MOUSE_FILTER_IGNORE
	mid.add_child(Sign.of(sign, 14))
	b.add_child(mid)
	return b

static func _square(b: Button) -> Button:
	for st: Array in [["normal", Color.TRANSPARENT, Look.TEXT_DIM], ["hover", Look.NIGHT_RULE, Look.TEXT], ["pressed", Look.NIGHT_RULE, Look.TEXT], ["disabled", Color.TRANSPARENT, Look.NIGHT_RULE]]:
		var box := Look.box(st[1], st[2], 0, 0)
		box.set_border_width_all(2)
		b.add_theme_stylebox_override(st[0], box)
	b.custom_minimum_size = Vector2(STEP, STEP)
	b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return b

static func top(c: Control) -> Control:
	c.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	return c

static func capital(s: String) -> String:
	return s.left(1).to_upper() + s.substr(1)

static func hold(c: Control, width: float) -> Control:
	Kit.fixed(c, width)
	c.size_flags_horizontal = Control.SIZE_FILL
	return c

static func actions(list: Array) -> Control:
	return Kit.flow(list, 8)
