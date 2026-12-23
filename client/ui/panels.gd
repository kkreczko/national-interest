class_name Panels
extends RefCounted

static func currency(c: int) -> String:
	return Game.defs.countries[c].currency.code if Game.defs.has("countries") else ""

static func name_later(b: Button, id: String) -> void:
	if id.begins_with("country:"):
		b.text = Game.country_name(int(id.get_slice(":", 1)))
	elif id.begins_with("region:"):
		b.text = Game.region_name(int(id.get_slice(":", 1)))
	else:
		var r: Dictionary = await Net.ask("world.name", {"entity": id})
		if is_instance_valid(b) and r.ok:
			b.text = r.result

static func swatch(c: int, w := 26) -> Control:
	var r := ColorRect.new()
	r.color = Color(str(Game.defs.countries[c].color))
	r.custom_minimum_size = Vector2(w, w * 0.62)
	r.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return r

static func country(c: int, size := 16) -> Control:
	return Kit.row([swatch(c, 18), Kit.link(Game.country_name(c), func() -> void: Game.open_panel.emit("country", {"country": c}), size)], 7)

static func act(id: String, preset := {}, label := "") -> Button:
	var b := Kit.button(label if label != "" else Game.action_text(id), func() -> void: Game.open_panel.emit("action", {"action": id, "params": preset}))
	b.tooltip_text = Game.action_text(id, true)
	b.disabled = not Game.can_act()
	return b

static func person_row(p: Dictionary, extra: Control = null) -> Control:
	var info := Kit.col(0)
	info.add_child(Kit.entity(p.id if p.id is String else "person:%d" % int(p.id), p.name))
	var line: String = p.get("position", "")
	if p.get("party_name") != null:
		line += " · " + str(p.party_name)
	info.add_child(Kit.para(line, 13, Look.CHALK_DIM))
	var r := Kit.row([Portrait.of(p, 38), info])
	if p.has("opinion") and p.opinion != null:
		var o := Kit.signed_bar(p.opinion, 70)
		o.tooltip_text = Kit.t("ui.opinion") + " " + Kit.signed(p.opinion)
		r.add_child(o)
	if extra:
		r.add_child(extra)
	return r

static func party_tag(p: Dictionary) -> Control:
	var c := ColorRect.new()
	c.color = Color(str(p.color))
	c.custom_minimum_size = Vector2(12, 12)
	c.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var l := Kit.text(p.short if str(p.get("short", "")) != "" else p.name, 15)
	l.tooltip_text = p.name
	l.mouse_filter = Control.MOUSE_FILTER_PASS
	var r := Kit.row([c, l], 6)
	r.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	return r
