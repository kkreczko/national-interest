extends Node

func _ready() -> void:
	for path in ["res://map/map.tscn", "res://ui/ui.tscn"]:
		if ResourceLoader.exists(path):
			add_child(load(path).instantiate())
	await Net.start_local()
