# Klient (Godot 4.6, GDScript)

- `core/`: połączenie (`Net`), stan i sygnały (`Game`), teksty (`I18n`), wygląd (`Look`). Zmiany tylko w porozumieniu.
- `map/`: scena `map.tscn` (Node3D): teren, granice, miasta, ruch, warstwy, kamera, wybór regionu. Nie zna paneli.
- `ui/`: scena `ui.tscn` (CanvasLayer): menu, paski, panele, gazeta, rozmowy. Nie zna mapy.
- Mapa i panele łączą się wyłącznie przez sygnały `Game`: `select("region:40")`, `show_layer("price", {"good": "natural_gas"})`, `open_panel`.
- Klient niczego nie liczy za serwer: pyta metodami z `docs/PROTOCOL.md` i wyświetla. Panele odświeżają się na `Game.refreshed`, tylko gdy są widoczne.
- Kolory i kroje pisma tylko z `Look`, teksty tylko z `i18n/{pl,en}/<część>.json`.
- Uruchomienie: `tools/bin/godot --path client`. Bez karty graficznej: `VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.x86_64.json` (renderowanie programowe, wolne, ale wierne).
- `NI_PORT=<port>` łączy z już działającym serwerem, `NI_SERVER=<ścieżka>` wskazuje program serwera.

## Widok bitwy i mapa wojskowa

- `ui/battle/view.gd`: pełnoekranowy widok jednej bitwy. Otwiera go `Game.open_panel.emit("battle", {"battle": id})`, z zakładki Bitwy, ze znacznika na mapie i z karty `alert.gd`. Na czas widoku mapa 3D jest wyłączona.
- `ui/battle/field.gd`: całe pole w jednym węźle rysowanym w `_draw`, a teren w `ground.gdshader`. Pozycje między krokami są interpolowane po `id`; serwer jest pytany tylko po kroku lub rozkazie.
- `symbols.gd` rysuje znaki sztabowe, `summary.gd` kartę wyniku. Własne wojska są niebieskie, przeciwnik czerwony; w podglądzie napastnik jest czerwony.
- Rozkazy i przyciski czasu widzi tylko strona dowodząca bitwą. Obserwator, edytor i sojusznik dowódcy mają sam podgląd. Gdy zaznaczone są własne oddziały, rozkaz dostają tylko one (artyleria: tylko zaznaczone baterie).
- Po werdykcie pole zostaje na ekranie pod kartą wyniku i można je obejrzeć, także po ponownym otwarciu bitwy.
- Klawisze: spacja prowadzi walkę lub ją wstrzymuje, 1–7 to rozkazy, F pokazuje całe pole, +/− zmienia skalę, Esc anuluje rozkaz lub zamyka widok.
- Dziennik łączy `log` serwera z dobowym bilansem strat i frontu, który widok liczy z kolejnych odpowiedzi. Tory ognia, ostrzał, naloty, przełamania i odwroty pochodzą z `events` serwera.
- `map/war_layer.gd`: warstwa `war` z linią frontu, zdobytym terenem, związkami przy odcinkach, strzałkami i znacznikami bitew. Granice regionów bierze z `map/data/borders.json`; po zmianie `map.json` trzeba uruchomić `python3 tools/map_borders.py`.
- Teksty są w `i18n/{pl,en}/battle.json`.
- Zrzuty i próby: scena `dev/battle.tscn`. `NI_ONLY` wybiera części (`alert,map,start,steps,order,end,hands,marker,tempo`), a `NI_SHOTS`, `NI_MAP`, `NI_COUNTRY`, `NI_MODE`, `NI_LANG` i `NI_PREFIX` ustawiają resztę. `hands` klika i naciska klawisze jak gracz, `tempo` mierzy klatki.
