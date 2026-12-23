extends Node
## Korzeń klienta: łączy się z serwerem, potem tworzy mapę i interfejs.
## Mapa: res://map/map.tscn, interfejs: res://ui/ui.tscn (CanvasLayer).

func _ready() -> void:
	for path in ["res://map/map.tscn", "res://ui/ui.tscn"]:
		if ResourceLoader.exists(path):
			add_child(load(path).instantiate())
	await Net.start_local()
