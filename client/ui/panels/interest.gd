extends PanelBase

const PURPOSES := ["vote", "verdict", "silence", "article", "loyalty", "influence"]
var _purpose := "loyalty"

func title() -> String:
	return Kit.t("panel.interest")

func tabs() -> Array:
	return ["fortune", "private_offers", "private_deals", "exposure", "purchases"]
