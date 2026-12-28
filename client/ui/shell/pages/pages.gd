class_name Pages
extends RefCounted

static func fill(p: PanelBase, tab: String) -> bool:
	match "%s/%s" % [str(p.get_script().resource_path).get_file().get_basename(), tab]:
		"society/population": await PopulationPage.fill(p)
		"society/hospitals": await HospitalsPage.fill(p)
		"cabinet/majority": await MajorityPage.fill(p)
		_: return false
	return true
