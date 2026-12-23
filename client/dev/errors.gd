extends Node

func _ready() -> void:
	I18n.lang = "en"
	for m in ["za mało kapitału politycznego: potrzeba 30, jest 12", "nieznane państwo XYZ", "„country”: nieznane państwo", "za daleko: 812 km", "nie ma takiej dwustronnej umowy (z bloku można tylko wystąpić)", "tura trwa 1, 3, 6 lub 12 miesięcy", "coś innego"]:
		print(I18n.error(m))
	get_tree().quit()
