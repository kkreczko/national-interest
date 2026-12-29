class_name ScenarioShare
extends RefCounted

const MAX_TEXT := 262144
const SAVE := "nisave"

static func play(scenario: Variant, turn: int, more := {}) -> Dictionary:
	var name: String = I18n.pick(scenario.name) if scenario is Dictionary and scenario.get("name") is Dictionary else ""
	var p := {"scenario": scenario, "lang": I18n.lang, "turn_months": turn, "name": name if name != "" else Kit.t("scenario.unnamed"), "llm": {}}
	p.merge(more, true)
	return await Game.new_game(p)

static func copy(scenario: Variant) -> void:
	var r: Dictionary = await Net.ask("scenario.share", {"scenario": scenario})
	if r.ok:
		DisplayServer.clipboard_set(str(r.result.code))
		Net.ask("record.shared", {"way": "code"})
	Game.notice.emit(Kit.t("scenario.copied", {"n": str(r.result.code).length()}) if r.ok else r.error, not r.ok)

static func paste() -> void:
	await _receive(DisplayServer.clipboard_get())

static func export(scenario: Variant) -> void:
	var r: Dictionary = await Net.ask("scenario.share", {"scenario": scenario})
	if not r.ok:
		Game.notice.emit(r.error, true)
		return
	_dialog(FileDialog.FILE_MODE_SAVE_FILE, str(r.result.file), ["*.json"], func(path: String) -> void:
		var f := FileAccess.open(path, FileAccess.WRITE)
		if f:
			f.store_string(str(r.result.text))
			f.close()
			Net.ask("record.shared", {"way": "file"})
		Game.notice.emit(Kit.t("scenario.exported", {"path": path}) if f else Kit.t("scenario.no_file"), f == null))

static func pick() -> void:
	_dialog(FileDialog.FILE_MODE_OPEN_FILE, "", ["*.json"], func(path: String) -> void: take(path))

static func pick_save(then: Callable) -> void:
	_dialog(FileDialog.FILE_MODE_OPEN_FILE, "", ["*." + SAVE], func(path: String) -> void:
		await take(path)
		then.call())

static func drop(paths: PackedStringArray) -> void:
	for p in paths.slice(0, 1):
		await take(p)

static func take(path: String) -> void:
	if path.get_extension().to_lower() == SAVE:
		await _import_save(path)
		return
	var f := FileAccess.open(path, FileAccess.READ)
	if f == null:
		Game.notice.emit(Kit.t("scenario.no_file"), true)
		return
	if f.get_length() > MAX_TEXT:
		Game.notice.emit(I18n.error("a scenario file may have at most 256 KB"), true)
		return
	await _receive(f.get_as_text())

static func _receive(text: String) -> void:
	var r: Dictionary = await Net.ask("scenario.receive", {"text": text.left(1048577)})
	if not r.ok:
		Game.notice.emit(r.error, true)
		return
	Game.open_panel.emit("scenario", {"scenario": r.result.scenario})

static func copy_save(file: String) -> void:
	var r: Dictionary = await Net.ask("save.code", {"file": file})
	if r.ok:
		DisplayServer.clipboard_set(str(r.result.code))
	Game.notice.emit(Kit.t("scenario.copied", {"n": str(r.result.code).length()}) if r.ok else r.error, not r.ok)

static func export_save(file: String) -> void:
	_dialog(FileDialog.FILE_MODE_SAVE_FILE, file + "." + SAVE, ["*." + SAVE], func(path: String) -> void:
		var f := FileAccess.open(path, FileAccess.WRITE)
		if f == null:
			Game.notice.emit(Kit.t("scenario.no_file"), true)
			return
		var at := 0
		while true:
			var r: Dictionary = await Net.ask("save.read", {"file": file, "from": at})
			if not r.ok:
				Game.notice.emit(r.error, true)
				return
			f.store_buffer(bytes(str(r.result.piece)))
			at = int(r.result.to)
			if at >= int(r.result.size):
				break
		f.close()
		Game.notice.emit(Kit.t("scenario.save_exported", {"mb": ceili(at / 1048576.0)}), false))

static func _import_save(path: String) -> void:
	var f := FileAccess.open(path, FileAccess.READ)
	if f == null:
		Game.notice.emit(Kit.t("scenario.no_file"), true)
		return
	var size := f.get_length()
	var at := 0
	while true:
		var raw := f.get_buffer(mini(6 << 20, size - at))
		var last := at + raw.size() >= size
		var r: Dictionary = await Net.ask("save.write", {"from": at, "piece": letters(raw), "last": last})
		if not r.ok:
			Game.notice.emit(r.error, true)
			return
		at += raw.size()
		if last:
			Game.notice.emit(Kit.t("scenario.save_imported", {"name": r.result.file}), false)
			return

static func bytes(s: String) -> PackedByteArray:
	return Marshalls.base64_to_raw(s.replace("-", "+").replace("_", "/") + "=".repeat((4 - s.length() % 4) % 4))

static func letters(raw: PackedByteArray) -> String:
	return Marshalls.raw_to_base64(raw).replace("+", "-").replace("/", "_").replace("=", "")

static func _dialog(mode: FileDialog.FileMode, name: String, filters: Array, then: Callable) -> void:
	var d := FileDialog.new()
	d.access = FileDialog.ACCESS_FILESYSTEM
	d.use_native_dialog = true
	d.file_mode = mode
	d.filters = PackedStringArray(filters)
	d.current_file = name
	d.file_selected.connect(func(path: String) -> void:
		then.call(path)
		d.queue_free())
	d.canceled.connect(d.queue_free)
	Engine.get_main_loop().root.add_child(d)
	d.popup_centered(Vector2i(900, 620))
