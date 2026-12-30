extends PanelBase

func _id() -> int:
	return int(args.region) if args.has("region") else maxi(0, Game.defs.regions.find_custom(func(r: Dictionary) -> bool: return r.iso3 == Game.defs.countries[Game.me()].iso3))

func title() -> String:
	return Game.region_name(_id())
