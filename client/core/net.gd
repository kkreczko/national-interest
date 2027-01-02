extends Node

signal pushed(kind: String, data: Variant)
signal connected
signal lost(reason: String)
signal answered(method: String, size: int, waited: int, read: int, used: int)

const DEFAULT_PORT := 7777
const HEAVY := 1 << 18
var _sock := StreamPeerTCP.new()
var _buf := PackedByteArray()
var _next := 1
var _waiting := {}
var _line: Array[Dictionary] = []
var _server_pid := -1
var _online := false

class Reply extends RefCounted:
	signal done(r: Dictionary)
	var method := ""
	var since := Time.get_ticks_usec()

func _ready() -> void:
	_sock.big_endian = true
	set_process(false)

func start_local() -> bool:
	var port := int(OS.get_environment("NI_PORT")) if OS.has_environment("NI_PORT") else 0
	if port == 0:
		port = _free_port()
		var exe := _server_path()
		if exe == "":
			lost.emit("server_missing")
			return false
		_server_pid = OS.create_process(exe, ["serve", "--port", str(port), "--alone", "20", "--child"])
		if _server_pid <= 0:
			lost.emit("server_failed")
			return false
	return await join("127.0.0.1", port, "")

func join(host: String, port: int, token: String) -> bool:
	for i in 100:
		_sock = StreamPeerTCP.new()
		_sock.big_endian = true
		if _sock.connect_to_host(host, port) == OK:
			while _sock.get_status() == StreamPeerTCP.STATUS_CONNECTING:
				_sock.poll()
				await get_tree().process_frame
			if _sock.get_status() == StreamPeerTCP.STATUS_CONNECTED:
				_sock.set_no_delay(true)
				_online = true
				set_process(true)
				var r: Dictionary = await ask("hello", {"token": token})
				if r.ok:
					connected.emit()
				return r.ok
		await get_tree().create_timer(0.1).timeout
	lost.emit("no_connection")
	return false

func ask(method: String, params: Dictionary = {}) -> Dictionary:
	if not _online:
		return {"ok": false, "error": I18n.error("no connection")}
	var id := _next
	_next += 1
	var reply := Reply.new()
	reply.method = method
	_waiting[id] = reply
	_send(id, method, params)
	return await reply.done

func _send(id: int, method: String, params: Dictionary) -> void:
	var body := JSON.stringify({"id": id, "method": method, "params": whole(params)}).to_utf8_buffer()
	_sock.put_u32(body.size())
	_sock.put_data(body)

func whole(v: Variant) -> Variant:
	if v is float and is_finite(v) and v == floorf(v) and absf(v) < 1e15:
		return int(v)
	if v is Dictionary:
		var d := {}
		for k in v:
			d[k] = whole(v[k])
		return d
	if v is Array:
		return v.map(whole)
	return v

func _process(_dt: float) -> void:
	_sock.poll()
	if _sock.get_status() != StreamPeerTCP.STATUS_CONNECTED:
		_drop("connection_closed")
		return
	var n := _sock.get_available_bytes()
	if n > 0:
		_buf.append_array(_sock.get_data(n)[1])
	var at := 0
	while _buf.size() - at >= 4:
		var size := (_buf[at] << 24) | (_buf[at + 1] << 16) | (_buf[at + 2] << 8) | _buf[at + 3]
		if _buf.size() - at - 4 < size:
			break
		_take(_buf.slice(at + 4, at + 4 + size))
		at += 4 + size
	if at > 0:
		_buf = _buf.slice(at)
	while not _line.is_empty() and WorkerThreadPool.is_task_completed(_line[0].task):
		var x: Dictionary = _line.pop_front()
		WorkerThreadPool.wait_for_task_completion(x.task)
		_receive(x.out[0], x.size, x.read)

func _take(raw: PackedByteArray) -> void:
	var from := Time.get_ticks_usec()
	var text := I18n.amounts(raw.get_string_from_utf8())
	if raw.size() < HEAVY and _line.is_empty():
		var m: Variant = JSON.parse_string(text)
		_receive(m, raw.size(), Time.get_ticks_usec() - from)
		return
	var out: Array = []
	var task := WorkerThreadPool.add_task(func() -> void: out.append(JSON.parse_string(text)), true)
	_line.append({"task": task, "out": out, "size": raw.size(), "read": Time.get_ticks_usec() - from})

func _forget() -> void:
	for x in _line:
		WorkerThreadPool.wait_for_task_completion(x.task)
	_line.clear()

func _receive(m: Variant, size: int, read: int) -> void:
	if not m is Dictionary:
		return
	if m.has("push"):
		var from := Time.get_ticks_usec()
		pushed.emit(m.push, m.get("data"))
		answered.emit("push " + str(m.push), size, 0, read, Time.get_ticks_usec() - from)
	elif m.get("id") != null and _waiting.has(int(m.id)):
		var r: Reply = _waiting[int(m.id)]
		_waiting.erase(int(m.id))
		if m.has("error"):
			m.error = I18n.error(str(m.error))
		var from := Time.get_ticks_usec()
		r.done.emit(m)
		answered.emit(r.method, size, from - r.since, read, Time.get_ticks_usec() - from)

func _drop(reason: String) -> void:
	_online = false
	set_process(false)
	_forget()
	for r in _waiting.values():
		r.done.emit({"ok": false, "error": I18n.error("connection lost")})
	_waiting.clear()
	lost.emit(reason)

func _free_port() -> int:
	var s := TCPServer.new()
	for p in range(DEFAULT_PORT, DEFAULT_PORT + 200):
		if s.listen(p, "127.0.0.1") == OK:
			s.stop()
			return p
	return DEFAULT_PORT

func _server_path() -> String:
	var name := "ni-server.exe" if OS.get_name() == "Windows" else "ni-server"
	var root := ProjectSettings.globalize_path("res://")
	for p in [OS.get_environment("NI_SERVER"), OS.get_executable_path().get_base_dir().path_join(name), root.path_join("../target/shared/release").path_join(name)]:
		if p != "" and FileAccess.file_exists(p):
			return p
	return ""

func _notification(what: int) -> void:
	if what == NOTIFICATION_EXIT_TREE:
		_forget()
	if what == NOTIFICATION_WM_CLOSE_REQUEST or what == NOTIFICATION_EXIT_TREE:
		if _server_pid > 0:
			if _online:
				_send(0, "game.leave", {"played": Game.played()})
			else:
				OS.kill(_server_pid)
			_server_pid = -1
