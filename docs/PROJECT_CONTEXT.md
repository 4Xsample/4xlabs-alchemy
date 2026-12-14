# Context de projecte

## Estat actual

Transmutator és un projecte Linux mantingut (versió interna `0.9.2`). La web és la interfície principal i la TUI continua disponible. L’[arquitectura](architecture.md) i la [referència](reference/api.md) descriuen el comportament implementat, no les propostes històriques.

L’increment fixa Python 3.14 i separa les dependències de desenvolupament de les d’execució. El YAML de configuració es llegeix i es desa fora del repo, a XDG o a la ruta indicada per `TRANSMUTATOR_CONFIG`. Els informes no es migren de lloc ara. L’aplicació no s’ha de tractar com a servei de xarxa: la protecció de les credencials de la configuració i el redisseny de l’API queden fora d’aquest increment.

La branca de desenvolupament amplia el [pla web](reference/api.md) amb audició i selecció manual d’edicions de Blu-ray/UHD. El suport no inclou DVD, desxifratge ni importació de subtítols. La TUI conserva el flux convencional. No despleguis la branca sense validar-la amb una font autoritzada i revisar els resultats.

## Qüestions obertes

- La [captura de la pantalla inicial](screenshots/01-web-home.png) prové d’una execució aïllada amb configuració sintètica i s’ha revisat visualment i amb OCR. No utilitzis captures de viu per ampliar la documentació.
- La suite i el build no certifiquen la compatibilitat amb versions concretes de Radarr, Sonarr, qBittorrent, servidors de mèdia o punts de muntatge reals. Per verificar-los cal una prova aprovada amb dades descartables.
- El llançador web de sobretaula (WebView) era una proposta, no un component lliurat.

## Increment següent

Prioritza el redisseny de credencials i els límits de l’API abans de plantejar accés remot. Separa la migració dels informes a XDG en un increment propi, amb còpia de seguretat i verificació de l’historial.
