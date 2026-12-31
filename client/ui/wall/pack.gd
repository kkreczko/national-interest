class_name Pack
extends RefCounted

const COLUMN := 118.0
const STEP := 6
const MOST := 24
const WIDE := 18
const ROW := 66.0
const GAP := 12.0

static func columns(wide: float) -> int:
	return clampi(int(wide / COLUMN / STEP) * STEP, STEP, MOST)

static func area(at: Rect2i, wide: float, cols: int) -> Rect2:
	var one := (wide + GAP) / cols
	return Rect2(roundf(at.position.x * one), at.position.y * ROW, roundf((at.position.x + at.size.x) * one) - roundf(at.position.x * one) - GAP, at.size.y * ROW - GAP)

static func cell(p: Vector2, wide: float, cols: int) -> Vector2i:
	return Vector2i(roundi(p.x / ((wide + GAP) / cols)), maxi(roundi(p.y / ROW), 0))

static func kept(tile: Dictionary, cols: int) -> Variant:
	var at: Variant = tile.get("at", {}).get(str(cols))
	return Rect2i(int(at[0]), int(at[1]), int(at[2]), int(at[3])) if at is Array and at.size() == 4 else null

static func nearest(tiles: Array, cols: int) -> int:
	var best := -1
	for t: Dictionary in tiles:
		for k: String in t.get("at", {}):
			var n := int(k)
			if best < 0 or absi(n - cols) < absi(best - cols) or absi(n - cols) == absi(best - cols) and n > best:
				best = n
	return best

static func lay(tiles: Array, cols: int) -> Dictionary:
	var out := {}
	var late: Array = []
	for t: Dictionary in tiles:
		var at: Variant = kept(t, cols)
		if at != null and at.position.x >= 0 and at.end.x <= cols and not hits(out, at):
			out[int(t.id)] = at
		else:
			late.append(t)
	var from := nearest(tiles, cols)
	var order := late.map(func(t: Dictionary) -> Array:
		var at: Variant = kept(t, from)
		return [at if at != null else Rect2i(0, 1 << 20, 4, 4), int(t.id)])
	order.sort_custom(func(a: Array, b: Array) -> bool: return a[0].position.y < b[0].position.y if a[0].position.y != b[0].position.y else a[0].position.x < b[0].position.x)
	for x: Array in order:
		out[x[1]] = room(out, Vector2i(_across(x[0].size.x, cols), x[0].size.y), cols)
	return settle(out)

static func _across(wide: int, cols: int) -> int:
	if cols > STEP:
		return mini(wide, cols)
	return cols / 2 if wide <= cols / 2 + 1 else cols

static func hits(places: Dictionary, at: Rect2i, but := -1) -> bool:
	for id: int in places:
		if id != but and places[id].intersects(at):
			return true
	return false

static func room(places: Dictionary, size: Vector2i, cols: int) -> Rect2i:
	var y := 0
	while true:
		for x in maxi(cols - size.x, 0) + 1:
			var at := Rect2i(Vector2i(x, y), size)
			if not hits(places, at):
				return at
		y += 1
	return Rect2i()

static func settle(places: Dictionary, held := -1) -> Dictionary:
	var order: Array = places.keys()
	var first := {}
	for id: int in order:
		first[id] = float(places[id].position.y)
	if held >= 0:
		var mine: Rect2i = places[held]
		for id: int in order:
			var r: Rect2i = places[id]
			if id != held and r.intersects(mine) and mine.position.y < r.position.y + r.size.y * 0.5:
				first[held] = minf(first[held], r.position.y - 0.5)
	order.sort_custom(func(a: int, b: int) -> bool: return first[a] < first[b] if first[a] != first[b] else places[a].position.x < places[b].position.x)
	var out := {}
	for id: int in order:
		var at: Rect2i = places[id]
		while hits(out, at):
			at.position.y += 1
		while at.position.y > 0 and not hits(out, Rect2i(at.position - Vector2i(0, 1), at.size)):
			at.position.y -= 1
		out[id] = at
	return out

static func rows(places: Dictionary) -> int:
	return places.values().reduce(func(n: int, r: Rect2i) -> int: return maxi(n, r.end.y), 0)
