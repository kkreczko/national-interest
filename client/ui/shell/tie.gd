class_name Tie
extends RefCounted

const BAR := 3.0
const FAR := 3.0

static func share(x: PackedFloat64Array, y: PackedFloat64Array) -> float:
	var n := x.size()
	var agree := 0.0
	for i in n:
		var a := x[i]
		var b := y[i]
		for j in i:
			var s := (a - x[j]) * (b - y[j])
			agree += 1.0 if s > 0.0 else 0.5 if s == 0.0 else 0.0
	return agree / maxf(n * (n - 1) * 0.5, 1.0)

static func chance(n: int) -> float:
	return BAR * 0.5 * sqrt(2.0 * (2.0 * n + 5.0) / (9.0 * n * (n - 1.0))) if n > 1 else 1.0

static func middle(list: PackedFloat64Array) -> float:
	return part(list, 0.5)

static func part(list: PackedFloat64Array, q: float) -> float:
	var s := list.duplicate()
	s.sort()
	var at := q * (s.size() - 1)
	return lerpf(s[int(at)], s[mini(int(at) + 1, s.size() - 1)], at - floorf(at))

static func fit(x: PackedFloat64Array, y: PackedFloat64Array) -> Vector2:
	var slopes := PackedFloat64Array()
	for i in x.size():
		for j in i:
			if x[i] != x[j]:
				slopes.append((y[i] - y[j]) / (x[i] - x[j]))
	if slopes.is_empty():
		return Vector2(0.0, middle(y))
	var a := middle(slopes)
	var rest := PackedFloat64Array()
	for i in x.size():
		rest.append(y[i] - a * x[i])
	return Vector2(a, middle(rest))

static func room(list: PackedFloat64Array) -> Array:
	var low := part(list, 0.25)
	var high := part(list, 0.75)
	var wide := (high - low) * FAR
	var a := INF
	var b := -INF
	for v in list:
		if v >= low - wide and v <= high + wide:
			a = minf(a, v)
			b = maxf(b, v)
	return [a, b]
