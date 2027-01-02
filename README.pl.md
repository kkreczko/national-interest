**Polski** · [English](README.md)

# National Interest

**Rządź państwem w prawdziwym świecie i sprawdź, co twoje pomysły naprawdę robią.**

![Europa w 2027 roku widziana z Warszawy: mapa, biurko ze sprawami, które na ciebie czekają, i koniec tury](docs/screenshots/night/hero.jpg)

National Interest to turowa gra strategiczna w wielkiej skali. Obejmujesz jedno z 59 w pełni symulowanych państw w styczniu 2027 roku albo w roku 2000, 2008, 2014 lub 2022 i rządzisz nim: jego budżetem i bankiem centralnym, ustawami i koalicjami, służbami specjalnymi, sojuszami i wojnami. Mapa i punkt wyjścia są zbudowane z prawdziwych danych. Ludzie, firmy i partie są wymyśleni, a każde z nich czegoś chce.

Nie ma tu drzewka technologii do przeklikania ani ekranu zwycięstwa. Jest państwo, świat, który odpowiada, i karta za każdą liczbą, która mówi dlaczego.

**[Pobierz na Windows](https://github.com/kkreczko/national-interest/releases/latest)** · **Linux:** `curl -fsSL https://github.com/kkreczko/national-interest/releases/latest/download/install-linux.sh | sh` · za darmo do użytku niekomercyjnego · po polsku i po angielsku

Zrzuty ekranu poniżej pochodzą z angielskiej wersji gry; cała gra ma pełne polskie tłumaczenie. Dokumenty, do których prowadzą odnośniki, są po angielsku.

## Napisz ustawę własnymi słowami

![Ustawa odczytana przez grę: co zmienia, ilu głosów brakuje jej w obu izbach, co zrobi prezydent i które partie są za](docs/screenshots/night/law.jpg)

Wpisz „znieść składki na ubezpieczenia społeczne”, „zakazać alkoholu” albo „znacjonalizować deweloperów”. Gra zamienia zdanie na zmiany, które potrafi zasymulować, i jeszcze przed głosowaniem mówi, które części ustawy zadziałają, a które są tylko symboliczne, kto zyska, a kto straci i jak prawdopodobnie podzieli się izba. Potem projekt musi przejść przez komisję, obie izby, prezydenta i trybunał konstytucyjny. Możesz wkleić cały program partii i patrzeć, jak staje się projektami ustaw; z grą przychodzą programy pięciu prawdziwych polskich partii, w tym internetowy mem potraktowany śmiertelnie poważnie.

Jak to działa: [ustawy i programy w podręczniku](docs/MANUAL.md#law-and-power) · [co może zmienić ustawa](docs/SPEC.md) · [biblioteka programów](docs/DATA.md)

## Każdy u władzy jest człowiekiem

![Rozmowa z liderem opozycji, który podaje swoją cenę](docs/screenshots/night/talk.jpg)

Ministrowie, posłowie, sędziowie, generałowie, prezesi i dziennikarze mają poglądy, umiejętności, lojalności, pieniądze i sekrety, i według nich działają. Kontrola skarbowa, która uderza w dużą firmę, obraca przeciwko tobie posła, który od niej zależy. Sekret wycieka, bo ktoś, kto go znał, miał motyw i znajomego dziennikarza, a jeśli znała go tylko jedna osoba, wiesz, kto to był. Z każdym możesz porozmawiać, każdego powołać, kupić, obserwować albo stracić.

![Sześcioro ludzi z gry: portret, który widzisz w rozmowie, a pod nim znak, który oznacza tę samą osobę na listach, w kolorze jej partii](docs/screenshots/night/faces.jpg)

Każda osoba ma własną twarz, ukształtowaną według zmierzonych ludzkich proporcji i wyrenderowaną z jej wiekiem, regionem i ubraniem: portret tam, gdzie ją spotykasz, i znak w kolorze jej partii wszędzie tam, gdzie jest jedną z wielu.

Jak to działa: [ludzie, sekrety i prasa](docs/MANUAL.md#people-secrets-and-the-press) · [co serwer wie o osobie](docs/PROTOCOL.md)

## Państwo działa samo, dopóki nie powiesz inaczej

![Sprawa na biurku: wybory obok siebie, z tym, ile każdy kosztuje i co zmienia](docs/screenshots/night/matter.jpg)

Rząd jest podzielony na trzynaście dziedzin, a każdą prowadzi minister, który jest symulowaną osobą. Dla każdej dziedziny wybierasz: moja, pytaj mnie albo prowadź sam. Wszystko, co ustawisz własną ręką, jest przypięte i ministrowie planują wokół tego; ten, który uważa, że się mylisz, może cię ostrzec, podać się do dymisji albo pójść do prasy. Sprawy, które wymagają ciebie, trafiają na biurko z terminem, powodem, dla którego przyszły właśnie do ciebie, i wyborami wyłożonymi razem z ich ceną.

Jak to działa: [kto czym kieruje](docs/MANUAL.md#the-state-runs-itself-and-you-are-in-command) · [gabinet i skrzynka spraw](docs/PROTOCOL.md)

## Powód za każdą liczbą

![Liczba otwarta obok swojej strony: z czego się składa, co ją poruszyło, na co wpływa i co możesz zrobić](docs/screenshots/night/why.jpg)

Zatrzymaj wskaźnik na liczbie, pojęciu, osobie albo działaniu. Karta mówi, co to jest, z jakich części się składa, co to poruszyło w tym roku, co to z kolei porusza i które dźwignie trzymasz w ręku, jako przyciski, które cię tam zabiorą. Słowa wewnątrz karty otwierają kolejne karty, więc deficyt prowadzi do emerytur, a emerytury do wieku emerytalnego bez opuszczania ekranu. Dla innych państw karta pokazuje to, co wiedzą twoje służby: liczbę, szacunek z przedziałem albo nic.

Jak to działa: [karty wyjaśnień](docs/CLIENT.md#explanation-cards)

## Gospodarka, która stawia opór

![Parkiet giełdy: indeks i to, co go poruszyło, oraz właściciele akcji, jedna moneta na każdą setną część](docs/screenshots/night/exchange.jpg)

Gospodarstwa domowe, firmy, banki i rządy kupują, sprzedają, pożyczają i bankrutują na rynkach około 80 dóbr. Ceny, stopy procentowe, kursy walut i migracje wynikają z tego, co oni robią, więc poprawiają to, co zepsujesz: tanie kredyty powiększają rynek mieszkań, a potem ich ceny; droższa ropa podnosi koszt przewiezienia wszystkiego innego. Pieniądz tylko przechodzi między rachunkami i to, co jedna strona płaci, druga dostaje. Każde państwo z giełdą ma ją naprawdę: z wymienionymi z nazwy posiadaczami, arkuszem zleceń, funduszami, krachami, które się rozlewają, i handlem z wykorzystaniem informacji poufnych, który da się wyśledzić.

Jak to działa: [reguły symulacji](docs/SPEC.md) · [giełda](docs/MANUAL.md#the-exchange) · [skąd pochodzi każda liczba](docs/DATA.md)

## Prześledź towar aż na sklepową półkę

![Łańcuch gazu ziemnego w Polsce: skąd przychodzi i którym gazociągiem albo portem, co z niego powstaje trzy ogniwa dalej i co na końcu płacą ludzie](docs/screenshots/night/chain.jpg)

Każdy towar ma stronę, która pokazuje, skąd przychodzi i dokąd idzie: z czego powstaje, które państwa go przysyłają i którym gazociągiem, portem albo przejściem, kto wytwarza go w kraju, kto go zużywa i co z niego powstaje kilka ogniw dalej, aż po to, co płacą gospodarstwa domowe. Droższy gaz dochodzi do nawozów, potem do zbóż, potem do żywności i inflacji, a każde ogniwo mówi, jaka część jego kosztu wisi na poprzednim. Niczego na tym rysunku nie napisano ręcznie: jest odczytany z receptur gałęzi przemysłu i z przepływów miesiąca.

![Warstwa mapy dla jednego towaru: gaz ziemny, kto go wytwarza i którędy płynie, z własnym handlem na zielono i czerwono na tle handlu innych państw](docs/screenshots/night/goods_map.jpg)

Ten sam towar można położyć na mapie: gdzie powstaje, którymi drogami płynie między państwami i kto od kogo zależy. Przy wyjaśnieniu każdej liczby stoi to, co ta liczba z kolei poruszyła, razem z wielkościami, a strona tury zaczyna się od łańcuchów, które się w niej poruszyły.

Jak to działa: [towary, łańcuchy i co czym porusza](docs/CLIENT.md#goods-chains-and-what-moves-what)

## Społeczeństwo policzone, a nie ocenione punktami

![Więzienia: kto siedzi, za co, jak długo i kto wraca](docs/screenshots/night/people.jpg)

Urodzenia, zgony i migracje według wieku. Na co ludzie umierają i dlaczego, ze szpitalami, które mają łóżka, lekarzy i kolejki. Więzienia, które się zapełniają i opróżniają. Drogi, które zabijają: przez alkohol, przez prędkość i przez stan nawierzchni. Grupy społeczne z własnymi interesami, wyznania i pokolenia, które zmieniają się powoli, opowieści, które rozchodzą się wśród nich i przez granice. Pandemia to konkretny patogen, który trzeba rozpoznać, zsekwencjonować, nauczyć się wykrywać i przeciw któremu trzeba zaszczepić ludzi, szybciej, gdy państwa się dzielą, i wolniej, gdy chomikują.

Jak to działa: [społeczeństwo i zdrowie publiczne](docs/MANUAL.md#society-and-public-health) · [dane o społeczeństwie](docs/DATA.md)

## Wojna na froncie i wojna wewnątrz państw

![Bitwa, którą dowodzisz: siedem zaznaczonych jednostek czeka na oś natarcia](docs/screenshots/night/battle.jpg)

O bitwach decydują formacje, zaopatrzenie, teren i pogoda; możesz dowodzić sam albo zostawić to generałom. Armie trzeba opłacać, wyposażać i uzupełniać, a długa wojna opróżnia skarb i fabryki, zanim opróżni koszary. Powstańcy, separatyści, milicje i kartele to ruchy ze sprawą, przywódcą, pieniędzmi i terenem, który trzymają, i powstają tam, gdzie ludzie są odcięci od władzy, a nie z tabeli rzutów kością. Świat zaczyna z wojnami swojego roku w toku: jest ich około pięćdziesięciu pięciu, jak w życiu.

Jak to działa: [wojna](docs/MANUAL.md#war) · [armia i wojna w protokole](docs/PROTOCOL.md)

## Pięć lat startowych, trzydzieści cztery „co by było, gdyby”

![Początek gry: rok, państwo albo scenariusz](docs/screenshots/night/start.jpg)

Zacznij przed pęknięciem bańki internetowej, w przededniu kryzysu finansowego, w zimie Majdanu, z rosyjskimi wojskami gromadzącymi się na granicy Ukrainy albo dziś. Albo zacznij od zmienionego świata: Tajwan objęty kwarantanną, Ameryka, która wróciła do domu, upadek dolara, rok bez lata. Scenariusze powstają w edytorze, udostępnia się je krótkim kodem albo szkicuje je model językowy z pytania zadanego własnymi słowami; model ustawia warunki, nigdy wynik.

Jak to działa: [starty historyczne](docs/MANUAL.md#historical-starts) · [scenariusze](docs/MANUAL.md#scenarios) · [format scenariusza](docs/DATA.md)

## Ucz się ekonomii, przeprowadzając eksperyment

![Lekcja: cło na sprzęt domowy, te same miesiące bez niego i nałożone na nie ceny pralek z 2018 roku](docs/screenshots/night/lesson.jpg)

Krótkie lekcje rozgrywane wewnątrz symulacji: dodrukuj pieniądze, zatrzymaj inflację stopą 19 procent, broń kursu, którego obronić się nie da, pozwól bankom upaść albo je ratuj, nałóż cło na pralki. Po twojej decyzji te same miesiące są odtwarzane bez niej i z pozostałymi wyborami, a na linie nakładany jest zapis historyczny z podanym źródłem. W grach obserwatora możesz pójść dalej: ponad sześćdziesiąt interwencji, od suszy po zamach stanu, wchodzi do świata tam, gdzie weszłoby prawdziwe zdarzenie, a ten sam świat można uruchomić wiele razy z nimi i bez nich i porównać.

![Zabawa w boga: susza namalowana na Hiszpanii i Portugalii, z podglądem tego, w co uderzy](docs/screenshots/night/god.jpg)

Jak to działa: [lekcje](docs/LESSONS.md) · [zabawa w boga i eksperymenty](docs/MANUAL.md#playing-god)

## Modele językowe na twoich warunkach

Gra działa bez modelu. Z modelem (Anthropic, OpenAI, DeepSeek, cokolwiek, co mówi protokołem OpenAI, albo model na twoim komputerze) dostajesz rozmowy własnymi słowami, lepsze czytanie ustaw, prasę, która pisze o tym, co się naprawdę wydarzyło, a jeśli to włączysz, także inne rządy, własnych ministrów, banki centralne i zarządy spółek, które decydują same. Model nigdy nie wymyśla ruchu: wybiera spośród tego, na co pozwalają reguły, i podaje powód, a lista pokazuje każdą taką decyzję obok tego, co zrobiłyby same reguły. Zanim się zgodzisz, widzisz, ile będzie kosztował miesiąc.

Jak to działa: [modele językowe w podręczniku](docs/MANUAL.md#language-models) · [modele w decyzjach](docs/PROTOCOL.md)

## Zrobione na szerokie biurko

Interfejs układa się na wszystkim, od laptopa po monitor 32:9: na szerokim ekranie wyjaśnienie liczby dokuje się obok jej strony, a mapa zachowuje miejsce, które zostało. Wielkość interfejsu to ustawienie o trzech stopniach. Muzyka jest generowana, podąża za stanem twojego państwa i można ją zastąpić własną.

## Ile w tym prawdy

Celem jest symulacja, a nie zestaw liczb mnożonych przez współczynniki, i projekt sam prowadzi przeciw sobie rachunek:

- **Miarą jest historia.** Częstości wojen, zamachów stanu, upadków rządów, niewypłacalności i recesji mają wynikać z mechanizmów i są mierzone na długich przebiegach całego świata względem zapisu historycznego. [docs/RECORDS.md](docs/RECORDS.md) zawiera przypadki historyczne z werdyktami.
- **Każda liczba ma oznaczenie.** Liczba w danych jest odczytana ze źródła, wzięta z drugiej ręki, dopasowana, fizyczna albo jest szacunkiem, i mówi, którym z nich. [docs/DATA.md](docs/DATA.md) wyjaśnia oznaczenia; [data/SOURCES.md](data/SOURCES.md) wymienia każde źródło i jego licencję.
- **Twierdzenia są sprawdzane względem placebo.** Efekt liczy się wtedy, gdy ma ten sam znak na każdym ziarnie losowym i wyraźnie odstaje od tego, co z tym samym światem robi nieszkodliwa ustawa.
- **Chybienia są zapisywane.** [docs/PLAN.md](docs/PLAN.md) wymienia, w czym każda część wciąż się myli. Dziś największe to załamania, które same się napędzają przez dziesięciolecia, starty historyczne i łańcuchy dostaw.

## Instalacja

Każda wersja, która przeszła pełny zestaw testów, jest publikowana na [stronie wydań](https://github.com/kkreczko/national-interest/releases/latest).

**Windows.** Pobierz `NationalInterest-Setup.exe` i uruchom. Instaluje się dla bieżącego użytkownika, bez uprawnień administratora. Instalator nie jest podpisany, więc za pierwszym razem Windows może ostrzec: wybierz „Więcej informacji”, a potem „Uruchom mimo to”.

**Linux.**

```sh
curl -fsSL https://github.com/kkreczko/national-interest/releases/latest/download/install-linux.sh | sh
```

Instaluje się do `~/.local/share/national-interest` i dodaje grę do menu aplikacji; ten sam skrypt z `--uninstall` ją usuwa. Gra aktualizuje się sama między sesjami, nigdy w trakcie: [docs/RELEASES.md](docs/RELEASES.md).

## Stan projektu

W budowie i grywalny. Nowe portrety przyjdą z najbliższymi wersjami. Zapis gry zrobiony w jednej wersji może się nie wczytać w późniejszej.

## Czytaj dalej

- **[Podręcznik](docs/MANUAL.md)**: pierwsza gra, każdy panel, jak działa świat, scenariusze, lekcje, dźwięk, modele językowe.
- **[Reguły symulacji](docs/SPEC.md)**, **[dane](docs/DATA.md)** i **[protokół między serwerem a klientem](docs/PROTOCOL.md)**.
- **[Klient](docs/CLIENT.md)**: karty, szerokie ekrany, portrety, wyglądy.

## Dla programistów

Serwer symulacji w Ruście (`crates/`), klient w Godot 4.6 (`client/`), dane w `data/`. Potrzebujesz Rusta, Godota 4.6 jako `tools/bin/godot` i [Git LFS](https://git-lfs.com):

```sh
tools/build.sh build --release -p ni-server
tools/bin/godot --path client --import
tools/bin/godot --path client
```

Układ modułów, testy i pakowanie są opisane w [podręczniku](docs/MANUAL.md#for-developers). Wszystko po stronie programistycznej jest po angielsku, w kodzie nie ma komentarzy, a wyjaśnienia mieszkają w `docs/`.

## Licencja

Za darmo do każdego użytku niekomercyjnego: graj, badaj, zmieniaj i udostępniaj, także ze swoimi zmianami, dopóki nikt na tym nie zarabia. Użytek komercyjny wymaga osobnej umowy z autorem, Konradem Kreczką (konradkreczko@gmail.com). Pełne warunki to [PolyForm Noncommercial License 1.0.0](LICENSE.md). Silnik, czcionki i dane źródłowe zachowują własne licencje: zobacz `tools/installer/NOTICE.txt` i [data/SOURCES.md](data/SOURCES.md).
