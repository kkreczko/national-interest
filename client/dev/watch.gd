extends Logger

static var _lines: Array[String] = []
static var _lock := Mutex.new()
static var _own: Logger = null

static func start() -> void:
	if _own == null:
		_own = new()
		OS.add_logger(_own)

static func take() -> Array[String]:
	_lock.lock()
	var out := _lines.duplicate()
	_lines.clear()
	_lock.unlock()
	return out

static func finish(tree: SceneTree, bad := 0) -> void:
	var left := take()
	for l in left:
		print("WRONG script error: ", l)
	if not left.is_empty():
		print("script errors: %d" % left.size())
	tree.quit(1 if bad > 0 or not left.is_empty() else 0)

func _log_error(_function: String, file: String, line: int, code: String, rationale: String, _editor: bool, kind: int, _traces: Array[ScriptBacktrace]) -> void:
	if kind != ERROR_TYPE_SCRIPT:
		return
	_lock.lock()
	_lines.append("%s:%d: %s" % [file.trim_prefix("res://"), line, rationale if rationale != "" else code])
	_lock.unlock()
