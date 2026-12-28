extends Camera3D

const FOV := 40.0
const NEAREST := 9.0
const WORLD := Vector2(8192, 4070)

var focus := Vector2(4180, 1360)
var span := 1400.0
var pixel := 1.0
var goal := Vector2(4180, 1360)
var reach := 2000.0
var goal_reach := 2000.0
var idle := false
var changed := true
var controls := true
var _speed := Vector2.ZERO
var _dragging := false
var _last := Transform3D()

func _ready() -> void:
	fov = FOV
	keep_aspect = Camera3D.KEEP_HEIGHT
	current = true

func farthest() -> float:
	var s := get_viewport().get_visible_rect().size
	var t := 2.0 * tan(deg_to_rad(FOV * 0.5))
	return minf((WORLD.y + 190.0) / t, WORLD.x * 0.985 / (t * s.x / maxf(s.y, 1.0)))

func breadth() -> float:
	var s := get_viewport().get_visible_rect().size
	return maxf(1.0, s.x / maxf(s.y, 1.0) * 9.0 / 16.0)

func pitch(d: float) -> float:
	var t := clampf(log(d / 14.0) / log(1500.0 / 14.0), 0.0, 1.0)
	return deg_to_rad(lerpf(44.0, 88.5, t * t * (3.0 - 2.0 * t) * 0.6 + t * 0.4))

func step(dt: float) -> void:
	if idle:
		goal.x += dt * 14.0
	elif controls:
		_keys(dt)
	goal_reach = clampf(goal_reach, NEAREST, farthest())
	var half := goal_reach * tan(deg_to_rad(FOV * 0.5))
	var low := minf(half - 95.0, WORLD.y * 0.5)
	goal.y = clampf(goal.y, low, WORLD.y - low)
	var k := 1.0 - exp(-dt * (1.6 if idle else 11.0))
	focus = focus.lerp(goal, k)
	reach = exp(lerpf(log(reach), log(goal_reach), k))
	if absf(reach - goal_reach) < reach * 0.0004:
		reach = goal_reach
	if focus.distance_squared_to(goal) < pow(reach * 0.00004, 2.0):
		focus = goal
	if absf(focus.x - WORLD.x * 0.5) > WORLD.x * 0.75:
		var turn := WORLD.x * signf(focus.x - WORLD.x * 0.5)
		focus.x -= turn
		goal.x -= turn
	place()

func place() -> void:
	var a := pitch(reach)
	span = 2.0 * reach * tan(deg_to_rad(FOV * 0.5))
	pixel = span / maxf(float(get_window().size.y), 1.0)
	position = Vector3(focus.x, sin(a) * reach, focus.y + cos(a) * reach)
	rotation = Vector3(-a, 0, 0)
	near = maxf(reach * 0.08, 0.05)
	far = reach * 8.0 + 60.0
	changed = transform != _last
	if changed and not idle:
		Screen.stir()
	_last = transform

func jump(at: Vector2, d: float) -> void:
	goal = at
	focus = at
	goal_reach = clampf(d, NEAREST, farthest())
	reach = goal_reach
	place()
	_last = Transform3D()
	changed = true

func fly(at: Vector2, d: float) -> void:
	at.x += WORLD.x * roundf((focus.x - at.x) / WORLD.x)
	goal = at
	goal_reach = d
	_speed = Vector2.ZERO

func ground_at(screen: Vector2, height := 0.0) -> Vector2:
	var o := project_ray_origin(screen)
	var n := project_ray_normal(screen)
	var t := (height - o.y) / minf(n.y, -0.001)
	return Vector2(o.x + n.x * t, o.z + n.z * t)

func slide(from: float, to: float) -> void:
	var tall := 2.0 * goal_reach * tan(deg_to_rad(FOV * 0.5))
	goal.x += (from - to) / maxf(get_viewport().get_visible_rect().size.y, 1.0) * tall

func zoom(factor: float, screen: Vector2) -> void:
	var next := clampf(goal_reach * factor, NEAREST, farthest())
	if absf(next - goal_reach) > goal_reach * 0.01:
		Sound.play("map.zoom")
	var g := ground_at(screen)
	goal = g + (goal - g) * (next / goal_reach)
	goal_reach = next

func drag(from: Vector2, to: Vector2) -> void:
	goal += ground_at(from) - ground_at(to)
	focus = goal

func _keys(dt: float) -> void:
	var v := Vector2.ZERO
	var owner_control := get_viewport().gui_get_focus_owner()
	if not (owner_control is LineEdit or owner_control is TextEdit or owner_control is SpinBox) and get_window().has_focus():
		for k: Array in [[KEY_A, KEY_LEFT, Vector2.LEFT], [KEY_D, KEY_RIGHT, Vector2.RIGHT], [KEY_W, KEY_UP, Vector2.UP], [KEY_S, KEY_DOWN, Vector2.DOWN]]:
			if Input.is_physical_key_pressed(k[0]) or (owner_control == null and Input.is_key_pressed(k[1])):
				v += k[2]
		if v == Vector2.ZERO and Screen.edge and get_window().mode in [Window.MODE_FULLSCREEN, Window.MODE_EXCLUSIVE_FULLSCREEN]:
			var m := get_viewport().get_mouse_position()
			var s := get_viewport().get_visible_rect().size
			v = Vector2(float(m.x >= s.x - 2.0) - float(m.x <= 1.0), float(m.y >= s.y - 2.0) - float(m.y <= 1.0))
	_speed = _speed.lerp(v.limit_length(1.0), 1.0 - exp(-dt * 9.0))
	if _speed.length_squared() > 0.0001:
		goal += _speed * span * 0.85 * dt
