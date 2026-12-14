# Context de projecte

## Estat actual

Transmutator és un projecte Linux mantingut (versió interna `0.9.2`). La web és la interfície principal i la TUI continua disponible. L’[arquitectura](architecture.md) i la [referència](reference/api.md) descriuen el comportament implementat, no les propostes històriques.

L’increment fixa Python 3.14 i separa les dependències de desenvolupament de les d’execució. El YAML de configuració es llegeix i es desa fora del repo, a XDG o a la ruta indicada per `TRANSMUTATOR_CONFIG`. Els informes no es migren de lloc ara. L’aplicació no s’ha de tractar com a servei de xarxa: la protecció de les credencials de la configuració i el redisseny de l’API queden fora d’aquest increment.

L’alfa de referència inclou el [pla web](reference/api.md) amb audició i selecció manual d’edicions de Blu-ray/UHD. El suport no inclou DVD, desxifratge ni importació de subtítols. La TUI conserva el flux convencional.

## Qüestions obertes

- La [captura de la pantalla inicial](screenshots/01-web-home.png) prové d’una execució aïllada amb configuració sintètica i s’ha revisat visualment i amb OCR. No utilitzis captures de viu per ampliar la documentació.
- La suite i el build no certifiquen la compatibilitat amb versions concretes de Radarr, Sonarr, qBittorrent, servidors de mèdia o punts de muntatge reals. Per verificar-los cal una prova aprovada amb dades descartables.
- El llançador web de sobretaula (WebView) era una proposta, no un component lliurat.

## Preparació de la beta oberta

L’alfa Linux és la referència de comportament, no una beta publicada. L’objectiu és reduir tant els requisits que instal·la l’usuari com les dependències mantingudes pel projecte. Mesura’ls per separat: empaquetar un binari no elimina el seu manteniment. No s’ha decidit migrar de llenguatge.

1. Desacoblar la web de la TUI: `report.py` importa `widgets.py` i carrega Textual fins i tot en mode web. Preservar les dues interfícies i separar els requisits opcionals. Distribuir el client compilat sense exigir Node.js ni npm a l’usuari final.
2. Aïllar els punts dependents del sistema: bloqueig amb `fcntl`, senyals de grup POSIX, publicació amb enllaços durs, càrrega de `libbluray.so.4` i execució del lector mitjançant `sys.executable`. Aquest últim no és necessàriament un intèrpret dins d’un paquet autocontingut.
3. Comparar un paquet Python amb un prototip Rust per al control de processos. Avaluar Tauri només com a opció d’escriptori: conservar el mode de servei sense sessió gràfica. No canviar d’encoder per comparar llenguatges.
4. Amb les mateixes fonts sintètiques, registrar requisits externs, mida instal·lada, arrencada, memòria, progrés, pausa, cancel·lació i recuperació. Validar ordre CAT/SPA/VO, àudio, HDR, sincronització, qualitat i mida de sortida. Verificar cada sistema en entorn net abans d’anunciar-ne suport. Linux primer; Windows i macOS són candidats, no promeses.

Abans d’obrir la beta, revisar les credencials, els límits de l’API, les llicències de redistribució dels còdecs i les actualitzacions de dependències natives. La migració dels informes a XDG continua sent un increment separat amb còpia de seguretat i verificació de l’historial.
