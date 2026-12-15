# 4Xlabs Alchemy — Media Processing Suite

**Powered by Transmutator**

## Per reprendre la feina

La font de veritat és el repositori de GitLab. Abans de reprendre la feina, actualitza les referències remotes i compara la branca local amb `origin/develop/alchemy`; no sobreescriguis canvis locals. Llegeix [AGENTS.md](../AGENTS.md), les decisions [D008–D016](decision-log.md) i el [flux actual](guides/process-media.md). La marca i el repartiment de responsabilitats estan decidits. L’arquitectura objectiu és Rust amb FFmpeg extern (C2, D013). FFmpeg i FFprobe provenen del sistema. Conservar la web actual; la TUI queda fora de la migració. Identitat objectiu: `4xlabs-alchemy`. Credencials externes per instància. Vegeu D014–D016 abans d’implementar aquests canvis. L’alfa `a8eea32` és la referència; `bf7cb49` retira `psutil`. Els [resultats de C](../bench/RESULTS.md) i les dades individuals estan disponibles. Els prototips romanen a les seves branques, fora del flux de l’alfa.

**Fase A · Informes i dependències.** Base `3c095f4`: 201 proves superades. Amb el desacoblament: 204 proves superades, inclosa l’obertura i el tancament de l’informe a la TUI Textual. Totes dues suites mantenen un avís de Starlette sobre `httpx`. En entorns nous amb configuració sintètica, `pip check` passa i el perfil `--web` redueix els paquets Python fixats de 34 a 26. Sense Textual ni Rich, el servidor genera Markdown i JSON i retorna HTTP 200 a `/`, `/api/report/latest` i `/api/report/history`. Client compilat amb `npm ci`, `npm run check` i `npm run build`, obert en Chromium sobre loopback sense Node.js ni npm al PATH del servidor.

**Fases D i E · candidat intern, no publicable.** Reprendre a `feature/alchemy-rust`, no a l’alfa. [Dictamen i diferències D1–D8](../bench/D.md), [proves i límits E24–E25](../bench/E.md), [execució del candidat](../alchemy/README.md). C2 funciona en laboratori; no s’ha acreditat la paritat de producte. D017 fixa com a referència HDR la ruta específica de l’alfa i conserva la VO si només està disponible en mono. El color SDR sense etiquetes coincideix amb HandBrake en les 24 combinacions documentades a D3. Hi ha un pilot d’usuari supervisat independent de l’alfa. Queden la revisió perceptiva i les condicions d’E25. No substituir l’alfa ni publicar la beta.

Fora de l’alfa, cada fase requereix commit i push a la branca de treball i verificació del SHA a GitLab (D012). No modifiquis l’alfa (`main` ni la instal·lació en ús) sense confirmació prèvia. No facis desplegaments, reinicis, canvis de nom operatius ni migracions de dades sense autorització. Si cal comprometre qualitat, compatibilitat, conservació de dades o el flux habitual, presenta alternatives i espera una decisió.

## Estat actual

Transmutator és un projecte Linux mantingut (versió interna `0.9.2`). A l’alfa la web és la interfície principal i la TUI continua disponible. L’[arquitectura](architecture.md) i la [referència](reference/api.md) descriuen el comportament implementat, no les propostes històriques.

L’increment fixa Python 3.14 i separa les dependències de desenvolupament de les d’execució. El YAML de configuració es llegeix i es desa fora del repo, a XDG o a la ruta indicada per `TRANSMUTATOR_CONFIG`. Els informes no es migren de lloc ara. L’aplicació no s’ha de tractar com a servei de xarxa: la protecció de les credencials de la configuració i el redisseny de l’API queden fora d’aquest increment.

L’alfa de referència inclou el [pla web](reference/api.md) amb audició i selecció manual d’edicions de Blu-ray/UHD. El suport no inclou DVD, desxifratge ni importació de subtítols. La TUI conserva el flux convencional.

## Qüestions obertes

- La [captura de la pantalla inicial](screenshots/01-web-home.png) prové d’una execució aïllada amb configuració sintètica i s’ha revisat visualment i amb OCR. No utilitzis captures de viu per ampliar la documentació.
- La suite i el build no certifiquen la compatibilitat amb versions concretes de Radarr, Sonarr, qBittorrent, servidors de mèdia o punts de muntatge reals. Per verificar-los cal una prova aprovada amb dades descartables.
- El llançador web de sobretaula (WebView) era una proposta, no un component lliurat.

## Producte i abast de l’alfa

Alchemy simplifica i uniformitza fitxers multimèdia: l’operador defineix l’estàndard de vídeo i àudio, tria un origen i una destinació i revisa les excepcions. La destinació pot coincidir amb l’origen com a objectiu de disseny; no és encara una operació validada. D016 fixa la casella opcional de substitució, el temporal verificat i la publicació segura. Cal provar-ho abans d’habilitar-ho. Les integracions amb serveis externs no defineixen el producte ni han de ser imprescindibles per processar carpetes locals.

La precisió dels presets és un requisit. Mantenir el JSON versionat de HandBrake com a format canònic sense confondre-la amb l’execució fidel de tots els paràmetres. Distingir els ajustos reproduïts, els substituïts per una política explícita i els no suportats. No acceptar degradacions silencioses. Conserva el preset original i identifica també les aproximacions. Consulta les [fonts de HandBrake](SOURCES.md).

## Aplicació, motor i integracions

**Automatitzar el que se sap i demanar només el que falta.** Origen → perfil → revisió d’excepcions → processament → destinació. Conservar les fases i categories de sempre. Per exemple: un MKV resolt pot continuar encara que quedi una ISO sense edició triada. Proposar català, castellà i VO sense duplicar ni endevinar la VO; permetre escoltar i corregir la pista al mateix pla. No afegir un selector de motors obligatori.

Conservar Radarr, Sonarr, qBittorrent i el lliurament a la carpeta de Plex (no pressuposa una API). Ampliar a Lidarr (més enllà de la categoria musical), Jellyfin i Seerr. Concretar les operacions i els permisos de cada servei abans d’implementar-los. Els serveis són opcionals per a l’usuari; l’extensibilitat és un requisit del projecte. Vegeu [D008](decision-log.md).

## Preparació de la beta oberta

L’alfa Linux és la referència de comportament, no una beta publicada. L’objectiu és reduir tant els requisits que instal·la l’usuari com les dependències mantingudes pel projecte. Mesura’ls per separat: empaquetar un binari no elimina el seu manteniment. La migració a Rust i la substitució progressiva de HandBrake per la CLI de FFmpeg estan aprovades.

1. **A · Dependències.** La web ja no carrega la TUI i es pot instal·lar per separat. `tools/build-web.sh` genera el paquet. `tools/check-web.sh dist/transmutator-web-*.tar.gz` ha verificat la suma, la instal·lació neta (26 paquets en lloc de 34), `pip check`, HTML, JS, CSS i informe JSON sense Node.js, npm, Textual ni Rich. Cal Python 3.14 i accés als paquets Python.
2. **B · Portabilitat.** Aïllats els punts dependents del sistema: bloqueig amb `fcntl`, senyals de grup POSIX, publicació amb enllaços durs, càrrega de `libbluray.so.4` i execució del lector mitjançant `sys.executable`. `tools/check-parity.sh` sobre còpies temporals: 201 proves a l’alfa i 209 a B, informes JSON, Markdown i Rich idèntics per a la mostra fixa. Verificació limitada a la suite i fonts sintètiques, sense validar discs comercials ni serveis externs.
3. **C · Experiments executats sobre el banc comú:** Python empaquetat, Rust amb FFmpeg extern i Rust amb les llibreries natives de FFmpeg. Opció escollida: C2. Conservar el mode de servei sense sessió gràfica. Avaluar la complexitat de distribució, dependències i manteniment, no la velocitat del llenguatge com a substitut del rendiment del còdec.
4. **D · Validació de C2 abans de substituir l’alfa.** Fixar versions, filtres, paràmetres i fonts sintètiques. Verificar com a regressions qualitat, mida, temps, memòria, ordre de pistes, sincronització i color. Comparar també progrés, pausa, cancel·lació i recuperació. Prioritat: Arch Linux; després altres distribucions Linux si són viables. No tancar la portabilitat a Windows o macOS, però no dedicar-hi desenvolupament ni anunciar-ne suport ara.
5. **E · Preparació de beta aprovada:** instal·lació, configuració inicial, presets, diagnòstic, credencials, actualitzacions, guies, llicències i proves en net. No implica publicar una beta ni declarar una versió 1.0.

Abans d’obrir la beta, revisar les credencials, els límits de l’API, les llicències de redistribució dels còdecs i les actualitzacions de dependències natives. La migració dels informes a XDG continua sent un increment separat amb còpia de seguretat i verificació de l’historial.

### Criteris del banc de la fase C

Una taula reproduïble per alternativa, amb ordres, versions, requisits externs, mida instal·lada, arrencada, temps de conversió, pic de memòria del conjunt de processos, mida de sortida i proves de control de feina. Separar dues preguntes:

- **Quant costa coordinar la mateixa feina?** Mateix material sintètic multipista, versions de biblioteques, còdecs, filtres i ajustos. Comprovar també què passa en interrompre i reprendre, amb poc espai o amb una sortida parcial.
- **Pot substituir l’alfa?** Comparar amb les rutes reals SDR (HandBrake) i HDR (FFmpeg), incloent-hi color, qualitat, sincronització, ordre i ajustos de cada àudio. Una prova comuna amb FFmpeg no demostra paritat amb HandBrake. Verificar també el lector de discs empaquetat. Marcar com a no verificat el que no s’hagi pogut provar.

La distribució serà FOSS, sense garantia i respectant les llicències de tercers. No confondre aquest model de distribució amb permís per degradar el resultat.

## Motors possibles després de la beta, potser després de la 1.0

Noms provisionals per reprendre el debat, no funcionalitats compromeses ni una obligació de crear quatre mòduls. Primer cal tenir una beta funcional. Quan hi hagi un cas d’ús real, revisar el nom, el límit entre motors i com preservar els originals.

| Nom provisional | Feina que podria resoldre |
| --- | --- |
| **Purifier** | Detectar i proposar la retirada de línies publicitàries dels subtítols sense confondre-les amb diàleg. |
| **Synchronizer** | Alinear subtítols amb l’àudio i lletres amb la música. |
| **Scribe** | Uniformitzar metadades internes i fitxers associats de la mateixa carpeta: NFO, SRT i lletres. |
| **Assayer** | Inspeccionar fonts i resultats, contrastar-los amb el perfil i informar de desviacions de qualitat. |

Això no canvia el tractament actual dels subtítols: aprofitar-ne les marques temporals per trobar diàleg no implica importar-los al resultat.
