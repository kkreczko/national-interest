extends Logger

const TURN := 600.0

static var _lines: Array[String] = []
static var _lock := Mutex.new()
static var _own: Logger = null
static var _over := false

static func start() -> void:
	Game.attended = not OS.has_environment("NI_UNATTENDED")
	if _own == null:
		_own = new()
		OS.add_logger(_own)
		Net.lost.connect(func(reason: String) -> void:
			if not _over:
				halt("the server is gone: " + reason))

static func take() -> Array[String]:
	_lock.lock()
	var out := _lines.duplicate()
	_lines.clear()
	_lock.unlock()
	return out

static func halt(why: String) -> void:
	var tree: SceneTree = Engine.get_main_loop()
	print("WRONG the trial stopped: ", why)
	finish(tree, 1)
	await tree.create_timer(3600.0).timeout

static func entered(r: Dictionary) -> Dictionary:
	if not r.ok:
		await halt("the server refused: " + str(r.error))
	return r

static func turn() -> void:
	var said: Array[String] = []
	var hear := func(words: String, bad: bool) -> void:
		if bad:
			said.append(words)
	Game.notice.connect(hear)
	await Game.end_turn()
	Game.notice.disconnect(hear)
	if not Game.busy:
		await halt("the turn did not start: " + "; ".join(said))
	await within(Game.turn_finished, TURN, "the turn did not end in %d s" % int(TURN))

static func deeds() -> void:
	if not OS.has_environment("NI_DO"):
		return
	for x: Dictionary in JSON.parse_string(OS.get_environment("NI_DO")):
		if x.get("method", "") == "turn":
			await turn()
			continue
		var r: Dictionary = await Net.ask(x.get("method", "action.execute"), x.merged({"country": Game.me()}))
		print("MESSAGE ", x.get("action", x.get("method", "")), " ", JSON.stringify(r).left(300))

static func within(news: Signal, seconds: float, why: String) -> void:
	var came := [false]
	news.connect(func(_told: Variant = null) -> void: came[0] = true, CONNECT_ONE_SHOT)
	var tree: SceneTree = Engine.get_main_loop()
	var until := Time.get_ticks_msec() + int(seconds * 1000.0)
	while not came[0]:
		if Time.get_ticks_msec() > until:
			await halt(why)
		await tree.process_frame

static func finish(tree: SceneTree, bad := 0) -> void:
	_over = true
	var left := take()
	for l in left:
		print("WRONG script error: ", l)
	if not left.is_empty():
		print("script errors: %d" % left.size())
	var code := 1 if bad > 0 or not left.is_empty() else 0
	print("the trial is over, code ", code)
	if OS.has_environment("NI_DONE"):
		var note := FileAccess.open(OS.get_environment("NI_DONE"), FileAccess.WRITE)
		note.store_string(str(code))
		note.close()
	tree.quit(code)

func _log_error(_function: String, file: String, line: int, code: String, rationale: String, _editor: bool, kind: int, _traces: Array[ScriptBacktrace]) -> void:
	if kind != ERROR_TYPE_SCRIPT:
		return
	_lock.lock()
	_lines.append("%s:%d: %s" % [file.trim_prefix("res://"), line, rationale if rationale != "" else code])
	_lock.unlock()
