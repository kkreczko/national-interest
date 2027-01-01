extends PanelBase

func title() -> String:
	return Kit.t("panel.guide")

func tabs() -> Array:
	return ["tasks", "turn", "compendium"]
