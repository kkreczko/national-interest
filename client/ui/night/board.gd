class_name NightBoard
extends Control

const HEAD := 30.0
const TALL := 58.0
var night: NightBook
var at := 0.0
var _list: Array = []
var _places := {}
var _rank := {}
var _votes: Array = []
var _ahead := {}

static func make(book: NightBook) -> NightBoard:
	var b := NightBoard.new()
	b.night = book
	b._list = book.order.filter(func(i: int) -> bool: return float(book.parties[i].votes) >= 0.02 or book.parties[i].seats != null and int(book.parties[i].seats) > 0).slice(0, 10)
	b.custom_minimum_size = Vector2(420, HEAD + TALL * b._list.size())
	b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	return b

func show_at(t: float, jump := false) -> void:
	at = t
	_votes = night.votes(t)
	_ahead = night.ahead(t)
	var by: Array = _votes if night.counted(t) > 0.0 else night.g.exit.votes if night.g.exit != null and not _ahead.is_empty() else []
	var list := _list.duplicate()
	if by.is_empty():
		list.sort_custom(func(a: int, b: int) -> bool: return a < b)
	else:
		list.sort_custom(func(a: int, b: int) -> bool: return float(by[a]) > float(by[b]))
	for k in list.size():
		_rank[list[k]] = k
		if jump or not _places.has(list[k]):
			_places[list[k]] = float(k)
	queue_redraw()

func _process(dt: float) -> void:
	for i: int in _places:
		var goal := float(_rank.get(i, 0))
		if absf(_places[i] - goal) > 0.001:
			_places[i] = lerpf(_places[i], goal, minf(dt * 7.0, 1.0))
			queue_redraw()

func _draw() -> void:
	var polled: bool = night.g.exit != null
	var seats := 0.0 if night.chief else 128.0
	var middle := size.x - seats - 92.0
	var from := 118.0
	Drawn.put(self, Look.ui_medium, Vector2(from, 18), NightBook.words("board.poll" if polled else "board.votes"), HORIZONTAL_ALIGNMENT_LEFT, middle - from, 13, Look.TEXT_DIM)
	Drawn.put(self, Look.ui_medium, Vector2(middle, 18), NightBook.words("board.counted"), HORIZONTAL_ALIGNMENT_RIGHT, 88, 13, Look.TEXT_DIM)
	if seats > 0.0:
		Drawn.put(self, Look.ui_medium, Vector2(size.x - seats, 18), NightBook.words("board.seats"), HORIZONTAL_ALIGNMENT_RIGHT, seats, 13, Look.TEXT_DIM)
	draw_rect(Rect2(0, HEAD - 4.0, size.x, 2), Look.TEXT)
	var most := 0.1
	for i: int in _list:
		most = maxf(most, float(night.parties[i].votes))
		if polled:
			most = maxf(most, float(night.g.exit.votes[i]))
	most = ceilf(most * 20.0 + 0.3) / 20.0
	for i: int in _list:
		var y: float = HEAD + float(_places.get(i, 0.0)) * TALL
		var tone := night.tone(i)
		var mine: bool = night.g.ruled.any(func(x: Variant) -> bool: return int(x) == i)
		draw_rect(Rect2(0, y + 9.0, 22, 22), tone)
		if mine:
			draw_rect(Rect2(0, y + 35.0, 22, 3), Look.TEXT)
		Drawn.put(self, Look.ui_bold, Vector2(32, y + 27.0), night.short(i), HORIZONTAL_ALIGNMENT_LEFT, from - 38.0, 18, Look.TEXT)
		var wide := middle - from - 8.0
		draw_rect(Rect2(from, y + 11.0, wide, 18), Look.NIGHT_RULE)
		var v: float = _votes[i] if not _votes.is_empty() else 0.0
		if v > 0.0:
			draw_rect(Rect2(from, y + 11.0, wide * clampf(v / most, 0.0, 1.0), 18), tone)
		if polled and not _ahead.is_empty():
			var said := float(night.g.exit.votes[i])
			draw_rect(Rect2(from + wide * said / most - 1.5, y + 6.0, 3, 28), Look.TEXT)
			var words := NightBook.words("board.said", {"n": I18n.percent(said, 1)})
			if v > 0.0:
				words += "   " + NightBook.words("board.gap", {"n": Kit.signed(v - said)})
			Drawn.put(self, Look.ui, Vector2(from, y + 47.0), words, HORIZONTAL_ALIGNMENT_LEFT, wide, 13, Look.TEXT_DIM)
		var entry: Variant = night.parties[i].get("entry")
		if entry != null and at >= night.last():
			var left := from + 158.0 if polled else from
			Drawn.put(self, Look.ui_medium, Vector2(left, y + 47.0), str(entry.short), HORIZONTAL_ALIGNMENT_RIGHT, size.x - left, 13, Look.AMBER if int(night.parties[i].seats) > 0 else Look.TEXT_DIM)
		Drawn.put(self, Look.ui_bold, Vector2(middle, y + 28.0), I18n.percent(v, 1) if v > 0.0 else "–", HORIZONTAL_ALIGNMENT_RIGHT, 88, 20, Look.TEXT)
		if seats > 0.0 and not _ahead.is_empty():
			var s: Array = _ahead.seats[i]
			Drawn.put(self, Look.ui_bold, Vector2(size.x - seats, y + 28.0), I18n.num(roundf(s[1]), 0), HORIZONTAL_ALIGNMENT_RIGHT, seats, 22, Look.TEXT)
			if roundi(s[0]) != roundi(s[2]):
				Drawn.put(self, Look.ui, Vector2(size.x - seats, y + 47.0), "%d–%d" % [roundi(s[0]), roundi(s[2])], HORIZONTAL_ALIGNMENT_RIGHT, seats, 13, Look.TEXT_DIM)
		draw_rect(Rect2(0, y + TALL - 1.0, size.x, 1), Look.NIGHT_RULE)
