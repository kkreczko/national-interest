extends Node

signal changed

const RESTART := 75
const MODES := ["auto", "ask", "off"]

var state := "none"
var mode := "auto"
var build := 0
var info := {}
var offer := {}
var progress := 0.0
var problem := ""
var map_data := "res://map/data/"
var size := 0
var _root := ""
var _here := ""
var _http: HTTPRequest
var _job := ""
var _thread: Thread
var _queue: Array = []
var _plan: Array = []
var _got := 0

func _ready() -> void:
	_root = OS.get_environment("NI_INSTALL")
	_here = OS.get_executable_path().get_base_dir()
	if not FileAccess.file_exists(map_data + "atlas.json"):
		map_data = _here.path_join("map/data") + "/"
	var here := _here.path_join("build.json")
	if FileAccess.file_exists(here):
		var d = JSON.parse_string(FileAccess.get_file_as_string(here))
		if d is Dictionary:
			info = d
	build = int(info.get("build", 0))
	var cfg := ConfigFile.new()
	cfg.load(I18n.SETTINGS)
	mode = str(cfg.get_value("updates", "mode", "auto"))
	if not installed():
		return
	_http = HTTPRequest.new()
	_http.max_redirects = 10
	_http.timeout = 0.0
	_http.request_completed.connect(_done)
	add_child(_http)
	set_process(false)
	if FileAccess.file_exists(_root.path_join("pending")):
		_to("ready")
	elif mode != "off":
		check()

func installed() -> bool:
	return _root != "" and build > 0 and feed() != ""

func feed() -> String:
	return OS.get_environment("NI_FEED") if OS.has_environment("NI_FEED") else str(info.get("feed", ""))

func set_mode(m: String) -> void:
	mode = m
	var cfg := ConfigFile.new()
	cfg.load(I18n.SETTINGS)
	cfg.set_value("updates", "mode", m)
	cfg.save(I18n.SETTINGS)
	if installed() and m != "off" and state in ["none", "current", "failed"]:
		check()

func healthy() -> void:
	if _root != "" and FileAccess.file_exists(_root.path_join("trial")):
		DirAccess.remove_absolute(_root.path_join("trial"))

func rejected() -> int:
	if _root == "" or not FileAccess.file_exists(_root.path_join("failed")):
		return 0
	return int(FileAccess.get_file_as_string(_root.path_join("failed")).strip_edges())

func check() -> void:
	if not installed() or _job != "":
		return
	_job = "manifest"
	_http.download_file = ""
	_to("checking")
	if _http.request(feed().path_join("manifest.json")) != OK:
		_fail("network")

func fetch() -> void:
	if state != "available" or _job != "":
		return
	DirAccess.make_dir_recursive_absolute(_root.path_join("versions/.download"))
	_queue = _plan.filter(func(x: Dictionary) -> bool: return not x.reuse)
	_got = 0
	progress = 0.0
	_to("downloading")
	set_process(true)
	_next()

func _next() -> void:
	if _queue.is_empty():
		_job = ""
		_to("installing")
		_thread = Thread.new()
		_thread.start(_install.bind(_plan.duplicate(true), str(int(offer.build))))
		return
	var f: Dictionary = _queue[0]
	_job = "archive"
	_http.download_file = _root.path_join("versions/.download").path_join(str(f.name))
	if _http.request(feed().path_join(str(f.name))) != OK:
		_fail("network")

func _plan_for(files: Dictionary) -> Array:
	var mine := {}
	var path := _here.path_join("parts.json")
	if FileAccess.file_exists(path):
		var d = JSON.parse_string(FileAccess.get_file_as_string(path))
		if d is Dictionary:
			mine = d
	var plan: Array = []
	for p in files.get("parts", []):
		var have: Dictionary = mine.get(str(p.part), {})
		plan.append({"part": str(p.part), "id": str(p.id), "name": str(p.name), "sha256": str(p.sha256), "size": int(p.size), "reuse": str(have.get("id", "")) == str(p.id), "files": have.get("files", [])})
	if plan.is_empty():
		plan.append({"part": "all", "id": "", "name": str(files.name), "sha256": str(files.sha256), "size": int(files.size), "reuse": false, "files": []})
	return plan

func restart() -> void:
	if state != "ready":
		return
	get_tree().root.propagate_notification(NOTIFICATION_WM_CLOSE_REQUEST)
	get_tree().quit(RESTART)

func _platform() -> String:
	return "windows" if OS.get_name() == "Windows" else "linux"

func _process(_dt: float) -> void:
	if _job == "archive" and size > 0:
		var p := clampf(float(_got + _http.get_downloaded_bytes()) / float(size), 0.0, 1.0)
		if absf(p - progress) > 0.01:
			progress = p
			changed.emit()
	if _thread != null and not _thread.is_alive():
		var ok: String = _thread.wait_to_finish()
		_thread = null
		set_process(false)
		if ok == "":
			_to("ready")
		else:
			_fail(ok)

func _done(result: int, code: int, _headers: PackedStringArray, body: PackedByteArray) -> void:
	var job := _job
	_job = ""
	if result != HTTPRequest.RESULT_SUCCESS or code != 200:
		_fail("network")
		return
	if job == "manifest":
		var d = JSON.parse_string(body.get_string_from_utf8())
		if not (d is Dictionary) or not d.get("files", {}).has(_platform()):
			_fail("manifest")
			return
		offer = d
		var n := int(d.get("build", 0))
		if n <= build or n == rejected():
			_to("current")
		elif _staged(n):
			_to("ready")
		else:
			_plan = _plan_for(d.files[_platform()])
			size = 0
			for x in _plan:
				if not x.reuse:
					size += int(x.size)
			_to("available")
			if mode == "auto":
				fetch()
	elif job == "archive":
		_got += int(_queue[0].size)
		_queue.pop_front()
		_next()

func _staged(n: int) -> bool:
	return FileAccess.file_exists(_root.path_join("pending")) and int(FileAccess.get_file_as_string(_root.path_join("pending")).strip_edges()) == n

func _install(plan: Array, name: String) -> String:
	var part := _root.path_join("versions/.partial")
	var down := _root.path_join("versions/.download")
	_wipe(part)
	var parts := {}
	for x in plan:
		var files: Array = x.files
		if x.reuse:
			for f in files:
				DirAccess.make_dir_recursive_absolute(part.path_join(f).get_base_dir())
				if DirAccess.copy_absolute(_here.path_join(f), part.path_join(f)) != OK:
					return "disk"
		else:
			var archive := down.path_join(str(x.name))
			if FileAccess.get_sha256(archive) != str(x.sha256).to_lower():
				DirAccess.remove_absolute(archive)
				return "checksum"
			var zip := ZIPReader.new()
			if zip.open(archive) != OK:
				return "archive"
			files = []
			for f in zip.get_files():
				if f.contains("..") or f.begins_with("/") or f.contains(":") or f.contains("\\"):
					zip.close()
					return "archive"
				if f.ends_with("/"):
					continue
				var to := part.path_join(f)
				DirAccess.make_dir_recursive_absolute(to.get_base_dir())
				var out := FileAccess.open(to, FileAccess.WRITE)
				if out == null:
					zip.close()
					return "disk"
				out.store_buffer(zip.read_file(f))
				out.close()
				if f != "parts.json":
					files.append(f)
			zip.close()
			DirAccess.remove_absolute(archive)
		if str(x.part) != "all":
			parts[str(x.part)] = {"id": str(x.id), "files": files}
	if not parts.is_empty():
		var list := FileAccess.open(part.path_join("parts.json"), FileAccess.WRITE)
		if list == null:
			return "disk"
		list.store_string(JSON.stringify(parts))
		list.close()
	if OS.get_name() != "Windows":
		for exe in ["NationalInterest.x86_64", "ni-server", "national-interest"]:
			if FileAccess.file_exists(part.path_join(exe)):
				FileAccess.set_unix_permissions(part.path_join(exe), 493)
	if not FileAccess.file_exists(part.path_join("NationalInterest.exe" if OS.get_name() == "Windows" else "NationalInterest.x86_64")):
		return "archive"
	var home := _root.path_join("versions").path_join(name)
	_wipe(home)
	if DirAccess.rename_absolute(part, home) != OK:
		return "disk"
	var fresh := home.path_join("national-interest.exe" if OS.get_name() == "Windows" else "national-interest")
	if FileAccess.file_exists(fresh):
		var mine := _root.path_join(fresh.get_file())
		if FileAccess.get_sha256(fresh) != FileAccess.get_sha256(mine):
			var staged := mine.get_basename() + ".new" if OS.get_name() == "Windows" else mine + ".new"
			DirAccess.copy_absolute(fresh, staged)
			if OS.get_name() != "Windows":
				FileAccess.set_unix_permissions(staged, 493)
	var mark := FileAccess.open(_root.path_join("pending"), FileAccess.WRITE)
	if mark == null:
		return "disk"
	mark.store_string(name)
	mark.close()
	return ""

func _wipe(dir: String) -> void:
	if not DirAccess.dir_exists_absolute(dir):
		return
	for d in DirAccess.get_directories_at(dir):
		_wipe(dir.path_join(d))
	for f in DirAccess.get_files_at(dir):
		DirAccess.remove_absolute(dir.path_join(f))
	DirAccess.remove_absolute(dir)

func _to(s: String) -> void:
	state = s
	problem = ""
	changed.emit()

func _fail(why: String) -> void:
	_job = ""
	set_process(false)
	state = "failed"
	problem = why
	changed.emit()
