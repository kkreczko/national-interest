class_name Grid
extends VBoxContainer

const FIELD := 26.0
const GAP := 3

static func of(heads: Array, rows: Array, names := 150.0) -> Grid:
	var g := Grid.new()
	g.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	g.add_theme_constant_override("separation", GAP)
	var top := g._row(names)
	for h: Dictionary in heads:
		if h.is_empty():
			top.add_child(g._space())
			continue
		var s := Sign.of(str(h.sign), 20.0, Look.TEXT_DIM)
		s.custom_minimum_size = Vector2(FIELD, 22)
		var box := CenterContainer.new()
		box.custom_minimum_size = Vector2(FIELD, 24)
		s.custom_minimum_size.x = Sign.wide(str(h.sign), 20.0)
		box.add_child(s)
		top.add_child(Cards.attach(box, str(h.topic)))
	g.add_child(top)
	for r: Dictionary in rows:
		var line := g._row(names, r.name)
		for f: Dictionary in r.fields:
			line.add_child(g._space() if f.is_empty() else field(f))
		for c: Control in r.get("after", []):
			line.add_child(c)
		g.add_child(line)
	return g

static func field(f: Dictionary) -> Control:
	var p := PanelContainer.new()
	var box := Look.box(f.get("tone", Look.CARD), Color.TRANSPARENT, 0, 0)
	p.add_theme_stylebox_override("panel", box)
	p.custom_minimum_size = Vector2(FIELD, FIELD)
	p.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	if str(f.get("sign", "")) != "":
		var middle := CenterContainer.new()
		middle.add_child(Sign.of(str(f.sign), 13.0, f.get("ink", Look.TEXT)))
		middle.mouse_filter = Control.MOUSE_FILTER_IGNORE
		p.add_child(middle)
	return Cards.attach(p, str(f.topic))

func _space() -> Control:
	var c := Control.new()
	c.custom_minimum_size.x = 14
	return c

func _row(names: float, name: Control = null) -> HBoxContainer:
	var h := HBoxContainer.new()
	h.add_theme_constant_override("separation", GAP)
	var c: Control = name if name != null else Control.new()
	c.custom_minimum_size.x = names
	h.add_child(c)
	return h
