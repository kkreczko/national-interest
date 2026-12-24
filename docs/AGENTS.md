# Zasady dla osób i agentów piszących moduły

- Najpierw przeczytaj `docs/PLAN.md`, `docs/SPEC.md` (szczególnie §3, §5, §9, §10), `docs/DATA.md` i cały `crates/ni-core/src`.
- Pracujesz w jednym drzewie roboczym razem z innymi. Zmieniasz tylko swoje ścieżki. Nie używasz `git stash`, `git reset`, `git checkout` na cudzych plikach ani `git add -A`. Budujesz i testujesz wyłącznie przez `tools/build.sh <argumenty cargo>` (jedna wspólna blokada na cały komputer, limit pamięci, `JOBS=4`); nigdy gołym `cargo`. Skrypt sam wybiera katalog wyników: główne drzewo buduje do `target/shared`, a każde dodatkowe drzewo robocze (`git worktree`) do własnego `<drzewo>/target/shared`, żeby kod z różnych drzew się nie mieszał. W dodatkowym drzewie wołaj skrypt z głównego drzewa pełną ścieżką. Dużych plików nie trzymaj w `/tmp` (to pamięć RAM).
- Jeżeli `data/world` jeszcze nie ma, zacznij od kodu; pliki pojawią się wkrótce. Nie twórz ich sam.
- Realizm przed prostotą, ale każdy mechanizm ma być widoczny dla gracza (przez zdarzenie, `Explain` albo panel) i mieć wpływ na inne systemy. Nie dodawaj mechanizmu, którego nic nie czyta.
- Żadnych stałych losowych szans tam, gdzie decyzja wynika z motywu, możliwości i okoliczności. Losowość tylko z `ctx.rng`.
- Wydajność: cały świat (ok. 200 państw, ponad 600 regionów) ma liczyć rok w kilka sekund. Mierz w `--release`. Dane państw licz równolegle (`par_iter_mut` na `countries`), jeśli to się opłaca; wynik nie może zależeć od kolejności wątków.
- Testy sprawdzają zachowanie, nie implementację. Uzupełnij je o scenariusze z planu, które dotyczą twojego modułu. Testy mają trwać poniżej minuty.
- Teksty gry po polsku i angielsku, naturalnym językiem, z poprawnymi znakami. Nazwy ludzi, firm i partii fikcyjne. Bez przemocy seksualnej i bez drastycznych opisów krzywdzenia dzieci.
- Nie uruchamiaj kolejnych agentów. Commit po każdym działającym etapie, z linią `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`.
- Na koniec: krótki raport, co działa, co jest uproszczone, liczby z testów i pomiarów, potrzeby wobec innych modułów.
- **W kodzie nie ma komentarzy** (`//`, `///`, `#`, docstringi). Wyjaśnienia trafiają do `docs/`. Sprawdza to `python3 tools/strip_comments.py --check`.
