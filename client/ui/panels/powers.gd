extends PanelBase

func title() -> String:
	return Kit.t("panel.powers")

func tabs() -> Array:
	return ["president", "upper", "committees", "court", "regions"]
