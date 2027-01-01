class_name Excerpt
extends RefCounted

const CLOSED := ["tools", "minds", "settings", "law/new_law", "law/programme", "intel/new_operation", "cabinet/ask", "cabinet/speech", "region/", "chronicle/record", "guide/turn"]

static func allowed(p: PanelBase) -> bool:
	var at := Pages.key(p, p.tab)
	return not at in CLOSED and not at.get_slice("/", 0) in CLOSED

static func _title(p: PanelBase) -> String:
	return p.title() if p.tab == "" else Kit.t("tab." + p.tab)

static func charts(c: Node) -> Array:
	var out: Array = [c] if c is Control and c.has_method("table") else []
	out.append_array(c.find_children("*", "Control", true, false).filter(func(n: Node) -> bool: return n.has_method("table")))
	return out.filter(func(x: Node) -> bool: return not x.has_meta("part") and x.table().size() > 1)

static func _seam(c: Node) -> bool:
	return c is ColorRect or c.get_class() == "Control" and c.get_script() == null and c.get_child_count() == 0

static func sections(p: PanelBase) -> Array:
	var out: Array = [{"head": null, "name": _title(p), "items": []}]
	for c: Node in p.body.get_children():
		if c.has_meta("old") or not c is Control:
			continue
		if c is Label and c.has_meta("heading"):
			out.append({"head": c, "name": c.text, "items": []})
		else:
			out.back().items.append(c)
	for s: Dictionary in out:
		while not s.items.is_empty() and _seam(s.items.back()):
			s.items.pop_back()
	return out

static func _key(words: String) -> String:
	for k: String in I18n._texts[I18n.lang]:
		var s: String = I18n._texts[I18n.lang][k]
		if s == words or s.length() == words.length() and Poster.capital(s) == words:
			return k
	return ""

static func spec(p: PanelBase, section: int, chart := -1, name := "") -> Dictionary:
	var all := sections(p)
	var s: Dictionary = all[section]
	var part := {"section": section, "of": all.size(), "text": s.name, "chart": chart}
	if s.head != null:
		var k := _key(s.name)
		if k != "":
			part.key = k
	var args := {}
	for k: String in p.args:
		if k != "tab" and (p.args[k] is String or p.args[k] is int or p.args[k] is float or p.args[k] is bool):
			args[k] = p.args[k]
	var view := Pages.view(p)
	var own := {}
	for v: Dictionary in p.get_script().get_script_property_list():
		if str(v.name).begins_with("_") and v.type in [TYPE_BOOL, TYPE_INT, TYPE_FLOAT, TYPE_STRING] and v.name != "_serial":
			own[v.name] = p.get(v.name)
	return {"kind": "page", "panel": str(p.get_script().resource_path).get_file().get_basename(), "tab": p.tab, "args": args, "view": view, "own": own, "part": part, "called": name if name != "" else s.name, "size": _size(p, s, chart)}

static func _size(p: PanelBase, s: Dictionary, chart: int) -> Array:
	var least := Vector2.ZERO
	if chart >= 0:
		var c := nth(s, chart)
		least = c.size if c else least
	else:
		for x: Control in s.items:
			least = Vector2(maxf(least.x, p.body.size.x), least.y + x.size.y + 12.0)
	return [clampi(ceili((least.x + 40.0) / Pack.COLUMN), 3, 9), clampi(ceili((least.y + 60.0) / Pack.ROW), 4, 10)]

static func nth(s: Dictionary, n: int) -> Control:
	var i := 0
	for x: Control in s.items:
		for c: Control in charts(x):
			if i == n:
				return c
			i += 1
	return null

static func find(p: PanelBase, part: Dictionary) -> Dictionary:
	var all := sections(p)
	var want := [Kit.t(str(part.key)) if part.has("key") else "", str(part.text)]
	if int(part.section) == 0:
		return all[0]
	for w: String in want:
		for s: Dictionary in all.slice(1):
			if w != "" and (s.name == w or s.name == Poster.capital(w)):
				return s
	for w: String in want:
		for s: Dictionary in all.slice(1):
			if w != "" and (s.name.begins_with(Poster.capital(w)) or Poster.capital(w).begins_with(s.name) and s.name != ""):
				return s
	return all[int(part.section)] if int(part.of) == all.size() else {}

static func lift(p: PanelBase, s: Dictionary, chart: Control, single: bool) -> Dictionary:
	if s.is_empty():
		return {}
	if single:
		if chart == null:
			return {}
		if chart.has_meta("card") and not chart.has_meta("card_subject"):
			chart.set_meta("card_subject", Cards.subject_of(chart))
		if chart.get_parent():
			chart.get_parent().remove_child(chart)
		return {"node": chart, "name": str(chart.get_meta("called", s.name))}
	var box := Kit.col(12)
	for x: Control in s.items:
		if x.get_parent() == p.body:
			p.body.remove_child(x)
			box.add_child(x)
	if box.get_child_count() == 0:
		box.free()
		return {}
	return {"node": box, "name": s.name}
