class_name RuledGrid
extends GridContainer

func _ready() -> void:
	sort_children.connect(queue_redraw)

func _draw() -> void:
	var cells := get_children().filter(func(c: Node) -> bool: return c is Control and c.visible)
	var gap := get_theme_constant("v_separation") * 0.5
	for i in range(0, cells.size(), columns):
		var low := 0.0
		for c: Control in cells.slice(i, i + columns):
			low = maxf(low, c.position.y + c.size.y)
		draw_rect(Rect2(0, roundf(low + gap), size.x, Look.form.grid), Look.TEXT if i == 0 else Look.PAPER_DIM.lerp(Look.RULE, 0.4))
