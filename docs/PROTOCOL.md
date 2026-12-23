# Protokół klient–serwer
Ramka: 4 bajty długości (big endian) + JSON UTF-8. Zapytanie `{id, method, params}`, odpowiedź `{id, ok, result|error}`, powiadomienie `{push, data}`.

Metody modułów mają postać `<moduł>.<metoda>`; każdy moduł dopisuje swoją sekcję poniżej.
