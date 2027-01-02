extends PanelBase

func title() -> String:
	return Kit.t("panel.decisions")

func tabs() -> Array:
	return DecisionsPage.FIELDS.keys()

func fill(t: String) -> void:
	await DecisionsPage.fill(self, t)
