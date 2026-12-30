class_name Export
extends RefCounted

const SHARP := 2
const EDGE := 28.0
const HEAD := 62.0
const FOOT := 34.0
const DIGITS := 6

static func folder() -> String:
	var home := OS.get_environment("NI_EXPORT")
	if home == "":
		home = OS.get_system_dir(OS.SYSTEM_DIR_DOCUMENTS)
	return home.path_join("National Interest") if home != "" else ProjectSettings.globalize_path("user://charts")

static func charts(p: PanelBase) -> Array:
	var out: Array = []
	var seen := {}
	var title := p.title() if p.tab == "" else Kit.t("tab." + p.tab)
	for c: Node in p.body.get_children():
		if c.has_meta("old"):
			continue
		if c is Label and c.has_meta("heading"):
			title = c.text
		for x: Node in ([c] if c.has_method("table") else []) + c.find_children("*", "Control", true, false).filter(func(n: Node) -> bool: return n.has_method("table")):
			if x.has_meta("part") or not x.is_visible_in_tree() or x.table().size() < 2:
				continue
			var name: String = str(x.get_meta("called", title))
			seen[name] = seen.get(name, 0) + 1
			out.append({"chart": x, "name": name if seen[name] == 1 else "%s %d" % [name, seen[name]]})
	return out

static func coin(c: Control, money: Dictionary) -> Control:
	if not money.is_empty():
		c.set_meta("money", money)
	return c

static func per(c: Control) -> float:
	return float(c.get_meta("money").per_unit) if c.has_meta("money") else 1.0

static func value(c: Control) -> String:
	return Kit.t("shell.export.value") + (", %s %s" % [Kit.t("unit.million"), c.get_meta("money").code] if c.has_meta("money") else "")

static func month(d: int) -> String:
	return "%d-%02d" % [d / 12, d % 12 + 1]

static func _cell(v: Variant, pl: bool) -> String:
	if v == null:
		return ""
	if v is float:
		var digits := maxi(DIGITS - 1 - int(floorf(log(maxf(absf(v), 1e-9)) / log(10.0))), 0)
		var text := String.num(v, digits)
		return text.replace(".", ",") if pl else text
	var s := str(v)
	return '"%s"' % s.replace('"', '""') if s.contains(";" if pl else ",") or s.contains('"') or s.contains("\n") else s

static func csv(rows: Array) -> String:
	var pl: bool = I18n.lang == "pl"
	return "\ufeff" + "\r\n".join(rows.map(func(r: Array) -> String: return (";" if pl else ",").join(r.map(func(v: Variant) -> String: return _cell(v, pl))))) + "\r\n"

static func _path(name: String, kind: String) -> String:
	var dir := folder()
	if DirAccess.make_dir_recursive_absolute(dir) != OK:
		return ""
	var stem := "%s %s %s" % [Game.country_name(Game.me()), month(Game.date()), name]
	for bad: String in ["/", "\\", ":", "*", "?", "\"", "<", ">", "|"]:
		stem = stem.replace(bad, "-")
	var at := dir.path_join("%s.%s" % [stem, kind])
	var n := 2
	while FileAccess.file_exists(at):
		at = dir.path_join("%s (%d).%s" % [stem, n, kind])
		n += 1
	return at

static func _tell(at: String, done: bool) -> String:
	Game.notice.emit(Kit.t("shell.export.done", {"path": at}) if done else Kit.t("shell.export.failed", {"path": folder()}), not done)
	return at if done else ""

static func numbers(x: Dictionary) -> String:
	var at := _path(x.name, "csv")
	var f := FileAccess.open(at, FileAccess.WRITE) if at != "" else null
	if f == null:
		return _tell(at, false)
	f.store_string(csv(x.chart.table()))
	f.close()
	return _tell(at, true)

static func picture(x: Dictionary) -> String:
	var at := _path(x.name, "png")
	var chart: Control = x.chart
	var home := chart.get_parent()
	if at == "" or home == null:
		return _tell(at, false)
	var place := chart.get_index()
	var size := chart.size
	var least := chart.custom_minimum_size
	var gap := Control.new()
	gap.custom_minimum_size = size
	gap.size_flags_horizontal = chart.size_flags_horizontal
	var view := SubViewport.new()
	view.size = Vector2i((size + Vector2(EDGE * 2.0, HEAD + FOOT)).ceil()) * SHARP
	view.size_2d_override = view.size / SHARP
	view.size_2d_override_stretch = true
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	var sheet := ColorRect.new()
	sheet.color = Look.SHEET
	sheet.theme = Look.theme
	sheet.size = Vector2(view.size / SHARP)
	view.add_child(sheet)
	var title := Kit.text(x.name, 22, Look.TEXT, Look.ui_bold)
	title.position = Vector2(EDGE, 18)
	sheet.add_child(title)
	var from := Kit.text("%s, %s. National Interest" % [Game.country_name(Game.me()), I18n.date(Game.date())], 13, Look.TEXT_DIM)
	from.position = Vector2(EDGE, sheet.size.y - 28.0)
	sheet.add_child(from)
	home.get_tree().root.add_child(view)
	home.remove_child(chart)
	home.add_child(gap)
	home.move_child(gap, place)
	sheet.add_child(chart)
	if chart.has_method("still"):
		chart.still(true)
	chart.position = Vector2(EDGE, HEAD)
	chart.size = size
	for i in 2:
		await RenderingServer.frame_post_draw
	var im := view.get_texture().get_image()
	sheet.remove_child(chart)
	if chart.has_method("still"):
		chart.still(false)
	if is_instance_valid(home) and home.is_inside_tree():
		home.add_child(chart)
		home.move_child(chart, gap.get_index())
		chart.custom_minimum_size = least
		home.remove_child(gap)
	else:
		chart.queue_free()
	gap.queue_free()
	view.queue_free()
	return _tell(at, im != null and im.save_png(at) == OK)
