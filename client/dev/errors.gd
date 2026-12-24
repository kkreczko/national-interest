extends Node

func _ready() -> void:
	I18n.lang = "pl"
	for m in ["not enough political capital: 30 needed, 12 available", "unknown country XYZ", "“country”: unknown country", "too far: 812 km", "there is no such bilateral treaty (a bloc can only be left)", "a turn lasts 1, 3, 6 or 12 months", "something else"]:
		print(I18n.error(m))
	get_tree().quit()
