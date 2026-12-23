# Klient (Godot 4.6, GDScript)

- `core/`: połączenie (`Net`), stan i sygnały (`Game`), teksty (`I18n`), wygląd (`Look`). Zmiany tylko w porozumieniu.
- `map/`: scena `map.tscn` (Node3D): teren, granice, miasta, ruch, warstwy, kamera, wybór regionu. Nie zna paneli.
- `ui/`: scena `ui.tscn` (CanvasLayer): menu, paski, panele, gazeta, rozmowy. Nie zna mapy.
- Mapa i panele łączą się wyłącznie przez sygnały `Game`: `select("region:40")`, `show_layer("price", {"good": "natural_gas"})`, `open_panel`.
- Klient niczego nie liczy za serwer: pyta metodami z `docs/PROTOCOL.md` i wyświetla. Panele odświeżają się na `Game.refreshed`, tylko gdy są widoczne.
- Kolory i kroje pisma tylko z `Look`, teksty tylko z `i18n/{pl,en}/<część>.json`.
- Uruchomienie: `tools/bin/godot --path client`. Bez karty graficznej: `VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.x86_64.json` (renderowanie programowe, wolne, ale wierne).
- `NI_PORT=<port>` łączy z już działającym serwerem, `NI_SERVER=<ścieżka>` wskazuje program serwera.
