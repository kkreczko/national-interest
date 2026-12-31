extends PanelBase

var _min := 35.0
var _own := true

func title() -> String:
	return Kit.t("panel.chronicle")

func tabs() -> Array:
	return ["events", "history", "why", "chain", "yearbook", "after", "beside", "ties", "years", "places", "record"]

func fill(t: String) -> void:
	if t != "record":
		return
	var d: Variant = await get_data("record.game")
	if d != null:
		RecordView.fill(add, section, d)
