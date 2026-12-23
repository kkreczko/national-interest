# National Interest

Turowa strategia o kierowaniu państwem w prawdziwym świecie od stycznia 2027. Prowadzisz jedno z kilkudziesięciu państw: gospodarkę, ustawy, koalicje, służby, dyplomację i wojnę. Ludzie, firmy i partie są zmyślone, mapa i punkt startu oparte na danych.

*A turn-based strategy about running a real country from January 2027. The interface is in Polish and English; you can switch in the settings.*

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

## Kod

| Katalog | Zawartość |
|---|---|
| `crates/ni-core` | świat, tury, polecenia, zapis, księga pieniędzy |
| `crates/ni-economy` | rynki, firmy, handel, budżet, banki, szara strefa |
| `crates/ni-politics` | parlament, partie, ustawy, wybory, ustrój |
| `crates/ni-people` | postacie, sekrety, przecieki, służby, media |
| `crates/ni-society` | grupy społeczne, nastroje, protesty |
| `crates/ni-nations` | dyplomacja, bloki, sankcje, wojna, AI państw |
| `crates/ni-climate` | pogoda, plony, klęski, zarządzanie kryzysowe |
| `crates/ni-llm` | dostawcy modeli |
| `crates/ni-server` | serwer, protokół, tryb wsadowy |
| `client` | gra w Godot: mapa i interfejs |
| `data` | dane świata i teksty, źródła w `data/SOURCES.md` |

Opis zasad jest w `docs/SPEC.md`, protokołu w `docs/PROTOCOL.md`.

```sh
tools/build.sh test --release --workspace
python3 tools/smoke.py target/shared/release/ni-server 12
python3 tools/monkey.py target/shared/release/ni-server 60 POL,CHN
tools/package_linux.sh
```
