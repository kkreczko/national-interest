extends PanelBase

func title() -> String:
	return Kit.t("panel.guide")

func tabs() -> Array:
	return ["briefing", "goals", "tasks", "turn", "compendium"]
