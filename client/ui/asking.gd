class_name Asking
extends RefCounted

signal changed
signal done(r: Dictionary)

const HEARD := ["talk", "law"]

static var talk := Asking.new("talk")
static var law := Asking.new("law")
static var why := Asking.new("why")
static var speech := Asking.new("speech")
static var premise := Asking.new("premise")
var of := ""
var running := false
var key := ""
var said := ""
var step := ""
var round := 0
var parts: Array = []
var since := 0
var kept := {}
var _game := 0

func _init(what: String) -> void:
	of = what

func ask(method: String, params: Dictionary, about: String, text: String) -> Dictionary:
	running = true
	key = about
	said = text
	step = "asked"
	round = 0
	parts = []
	kept = {}
	since = Time.get_ticks_msec()
	if not Net.pushed.is_connected(_hear):
		Net.pushed.connect(_hear)
		Game.game_changed.connect(func() -> void:
			_game += 1
			kept = {})
	var r: Dictionary = await Net.ask(method, params)
	running = false
	done.emit(r)
	return r

func hold(method: String, params: Dictionary, text: String) -> void:
	var game := _game
	var r: Dictionary = await ask(method, params, "", text)
	if game != _game or kept.get("seen", false):
		return
	kept = {"text": text, "reply": r}
	Game.notice.emit(Kit.t("asking.%s.ready" % of) if r.ok else str(r.error), not r.ok)

func show_in(out: Container) -> Dictionary:
	Kit.clear(out)
	if running:
		var game := _game
		out.add_child(AskingLine.of(self))
		out.add_child(Kit.dim(Kit.t("asking.leave"), 13))
		var r: Dictionary = await done
		if not is_instance_valid(out) or not out.is_inside_tree() or game != _game:
			return {}
		kept = {"text": said, "reply": r, "seen": true}
		Kit.clear(out)
	return kept.get("reply", {})

func stop() -> void:
	if running:
		Net.ask("ask.stop", {"of": of})

func seconds() -> int:
	return int((Time.get_ticks_msec() - since) / 1000.0)

func _hear(kind: String, data: Variant) -> void:
	if kind != of or not running or not data is Dictionary:
		return
	step = str(data.step)
	round = int(data.get("round", 0))
	parts = data.get("parts", data.get("changes", []))
	changed.emit()

func line() -> String:
	var word := "asking.%s.%s" % [of, step]
	if of == "law" and round > 0 and step != "weighing":
		word = "asking.law.again"
	return Kit.t(word) + "  " + Kit.t("asking.seconds", {"n": seconds()})

static func stopped(r: Dictionary) -> bool:
	return not r.ok and str(r.error) == I18n.error("stopped by the player")
