class_name Trend
extends RefCounted

static var _seen := {}
static var _game := ""

static func note(key: String, value: float) -> void:
	var game := Inbox.tag("")
	if game != _game:
		_game = game
		_seen.clear()
	var now := int(Game.date())
	var list: Array = _seen.get(key, [])
	if not list.is_empty() and list[-1][0] == now:
		list[-1][1] = value
	else:
		list.append([now, value])
		if list.size() > 2:
			list.pop_front()
	_seen[key] = list

static func way(key: String, least := 0.0005) -> int:
	var list: Array = _seen.get(key, [])
	if list.size() < 2:
		return 0
	var d: float = list[1][1] - list[0][1]
	return 0 if absf(d) < least else 1 if d > 0.0 else -1

static func arrow(way_now: int, good: int, tall := 11.0) -> Control:
	if way_now == 0:
		return Kit.fixed(Control.new(), tall)
	var tone := Look.TEXT_DIM if good == 0 else Look.GREEN if way_now == good else Look.fill(Look.RED)
	return Sign.of("up" if way_now > 0 else "down", tall, tone)
