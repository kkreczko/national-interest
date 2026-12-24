# National Interest

Turowa strategia o kierowaniu państwem w prawdziwym świecie. Zaczynasz w styczniu 2027 albo w jednym ze startów historycznych (2000, 2008, 2014, 2022). Prowadzisz jedno z kilkudziesięciu państw: gospodarkę, ustawy, koalicje, służby, dyplomację i wojnę. Ludzie, firmy i partie są zmyślone, mapa i punkt startu oparte na danych.

*A turn-based strategy about running a real country, starting in January 2027 or from a historical start (2000, 2008, 2014, 2022). The interface is in Polish and English; you can switch in the settings.*

## Uruchomienie

Paczka: rozpakuj i włącz `./national-interest`. Serwer symulacji startuje sam.

Ze źródeł potrzebne są Rust i Godot 4.6 w `tools/bin/godot`:

```sh
tools/build.sh build --release -p ni-server
tools/bin/godot --path client --import
tools/bin/godot --path client
```

## Tryby

- **Gra**: prowadzisz jedno państwo. Nie ma narzuconego celu. W menu gry kończysz rządy, kiedy chcesz, i dostajesz ich ocenę.
- **Obserwator**: patrzysz, jak świat radzi sobie sam.
- **Edytor**: zmieniasz dowolne państwo i wydajesz za nie decyzje. Dobre do testowania.

## Modele językowe

Gra działa bez modelu. Model dodaje rozmowy własnymi słowami, lepsze czytanie ustaw i artykuły prasowe, a także państwa sterowane przez AI.

W ustawieniach wybierasz dostawcę (Anthropic, OpenAI, DeepSeek i inne zgodne z OpenAI) i wpisujesz klucz albo pobierasz model działający na tym komputerze. Klucze leżą w katalogu ustawień użytkownika, a nie w zapisach gry.

### Model na własnym komputerze

1. Pobierz wydanie [llama.cpp](https://github.com/ggml-org/llama.cpp/releases) dla swojego systemu (dla kart NVIDIA i AMD wystarczy wersja Vulkan) i rozpakuj je do `~/.config/national-interest/local/runtime/` albo dodaj `llama-server` do ścieżki systemowej. Inne miejsce wskażesz zmienną `NI_LLAMA_SERVER`.
2. Włóż plik modelu `.gguf` do `~/.config/national-interest/local/models/` albo wklej jego adres w ustawieniach, w zakładce modelu lokalnego. Rozsądny rozmiar to ok. 4 mld parametrów w kwantyzacji Q4 (plik ok. 3 GB), np. Bielik 4.5B v3 dla polszczyzny.
3. W tej samej zakładce włącz „Używaj modelu na tym komputerze”. Gra sama uruchamia i zamyka `llama-server`, a przy błędzie pokazuje jego przyczynę.

Model lokalny jest używany, gdy nie ma dostawcy z kluczem albo gdy dostawca odmówi lub zawiedzie. Na laptopowej karcie z 6 GB pamięci odpowiedź w rozmowie trwa kilkanaście sekund, a zamiana tekstu ustawy na przepisy 2–3 minuty, bo katalog przepisów ma ok. 15 tys. tokenów. Małe modele częściej mylą się w ustawach niż modele z chmury; gra odrzuca wtedy niepoprawną odpowiedź i wraca do zwykłego czytania ustaw.

## Kod

| Katalog | Zawartość |
|---|---|
| `crates/ni-core` | świat, tury, polecenia, zapis, księga pieniędzy |
| `crates/ni-economy` | rynki, firmy, handel, budżet, banki, szara strefa |
| `crates/ni-politics` | parlament, partie, ustawy, wybory, ustrój |
| `crates/ni-people` | postacie, sekrety, przecieki, służby, media |
| `crates/ni-society` | grupy społeczne, nastroje, protesty, wyznania, pandemie, pokolenia |
| `crates/ni-nations` | dyplomacja, bloki, sankcje, organizacje międzynarodowe, wojna, AI państw |
| `crates/ni-climate` | pogoda, plony, klęski, zarządzanie kryzysowe |
| `crates/ni-military` | związki taktyczne, front, bitwy, lotnictwo, flota, uderzenia strategiczne, siły jądrowe |
| `crates/ni-tech` | dziedziny techniki mierzone rokiem rozwoju, przełomy, wyścigi, megaprojekty |
| `crates/ni-llm` | dostawcy modeli |
| `crates/ni-server` | serwer, protokół, tryb wsadowy |
| `client` | gra w Godot: mapa i interfejs |
| `data` | dane świata i teksty, źródła w `data/SOURCES.md` |

Opis zasad jest w `docs/SPEC.md`, protokołu w `docs/PROTOCOL.md`, plan i kolejka prac w `docs/PLAN.md`. Projekt jest w budowie: gospodarka w horyzoncie kilkudziesięciu lat i starty historyczne są jeszcze strojone.

```sh
tools/build.sh test --release --workspace
python3 tools/smoke.py target/shared/release/ni-server 12
python3 tools/monkey.py target/shared/release/ni-server 60 POL,CHN
tools/package_linux.sh
```
