extends Node

func _ready() -> void:
	var bad := 0
	for dir in ["res://core", "res://ui", "res://ui/panels", "res://ui/widgets", "res://ui/cards", "res://ui/battle", "res://ui/crisis", "res://ui/god", "res://ui/inbox", "res://ui/lesson", "res://ui/scenario", "res://ui/sound", "res://sound", "res://map"]:
		for f in DirAccess.get_files_at(dir):
			if f.ends_with(".gd"):
				var s: GDScript = load(dir.path_join(f))
				if s == null or not s.can_instantiate():
					bad += 1
					print("WRONG SCRIPT ", dir.path_join(f))
	print("scripts checked, errors: ", bad)
	get_tree().quit(1 if bad else 0)
