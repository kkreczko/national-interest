extends Node

func _ready() -> void:
	var bad := 0
	for dir in ["res://core", "res://ui", "res://ui/panels", "res://ui/widgets", "res://ui/battle", "res://ui/crisis", "res://map"]:
		for f in DirAccess.get_files_at(dir):
			if f.ends_with(".gd"):
				var s: GDScript = load(dir.path_join(f))
				if s == null or not s.can_instantiate():
					bad += 1
					print("ZŁY SKRYPT ", dir.path_join(f))
	print("skrypty sprawdzone, błędów: ", bad)
	get_tree().quit(1 if bad else 0)
