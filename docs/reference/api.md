# Referència de l’API local

Contrastat el 2026-12-16 amb el codi de la beta 1 i la referència Python. Els apartats a partir de «Transmutator» corresponen només a Python.

**Contingut**

1. [Alchemy amb Rust](#alchemy-amb-rust)
2. [Transmutator amb Python](#transmutator-amb-python)
3. [Configuració, escaneig i pla](#configuració-escaneig-i-pla)
4. [Execució i estat](#execució-i-estat)
5. [Informes](#informes)
6. [Notes d’ús](#notes-dús)
7. [Discs i audició](#discs-i-audició)

## Alchemy amb Rust

`POST /api/pipeline/start` admet `audio_labels` opcional: `{"video-id":{"2":"VO + comentaris"}}`. La clau interior és l’índex d’àudio d’entrada `hb_index` seleccionat, no la posició de sortida. Màxim 100 caràcters sense controls. S’aplica a `name` i `handler_name` de la pista MP4 corresponent; un nom buit no imposa cap canvi.

`GET /api/diagnostics/{report_id}` descarrega els segments conservats en ordre cronològic (`application/x-ndjson`, una línia JSON per esdeveniment); 404 si no hi ha registre. Usa `report_id` de l’informe, no `diagnostic_id` (correspon a `batch`). `diagnostic_available` indica disponibilitat en consultar l’informe.

Als resums nous, `original_size` i `output_size` només sumen èxits amb totes dues mides conegudes. `size_delta` és sortida menys entrada en bytes: positiu indica creixement. `total_original_size` inclou també les entrades fallides conegudes; `total_output_size` suma les sortides reeixides. No calculis l’estalvi restant aquests dos totals.

Contracte de [web.rs](../../alchemy/src/web.rs). El pilot comparteix la cua entre navegadors. Les escriptures requereixen l’origen de la web. L’API no és una interfície pública estable.

| Operació | Resultat |
|---|---|
| `GET /api/autostart` | `available`, i si està disponible, `enabled` i `linger`. Sense l’auxiliar del pilot retorna `available: false`. |
| `PUT /api/autostart` | Cos `{"enabled":true}` o `{"enabled":false}`. Comprova l’estat retornat per systemd. Independent del lot i del pla. Error 409 si no es confirma. |
| `GET /api/config`, `PUT /api/config` | [Configuració parcial](configuration.md), sense retornar claus. Desar invalida el pla i requereix cua inactiva. |
| `GET /api/folders` | `kind` i `path`; ruta buida per llistar arrels. `report` inclou noms de fitxer. |
| `POST /api/arr/test`, `POST /api/qbittorrent/test` | Prova sense persistir. Consulta `success` i `error`. |
| `POST /api/plan` | Amb `local_staging=false`, ignora Importar i Enviar encara que el client els demani. Utilitza `selection` retornat per iniciar el lot. |
| `GET /api/status` | `local_staging`, `extract_done` i `extract_total`, `transform_done` i `transform_total`, `load_done` i `load_total` (comptadors enters de fitxers). `waiting` indica una fila preparada per a la fase següent; `pending`, pendent d’entrar a la cua. `files` amb estat, progrés, fase, ETA i transferència per fila. En paral·lel, no extrapolar l’ETA d’una fila al lot. |
| `POST /api/scan` | Genera un catàleg amb `pipeline_selection` sense substituir el pla. `GET /api/scan` retorna els fitxers de l’estat de la cua. |
| `POST /api/pipeline/start` | Requereix el `plan_id` vigent. `audio_plan` associa identificadors a llistes ordenades de pistes. `disc_editions` indica les edicions triades. |
| `POST /api/pipeline/reorder` | `ordered_ids`: llista de cadenes amb els mateixos identificadors de la cua activa, sense omissions ni duplicats nous. |
| `POST /api/pipeline/pause`, `POST /api/pipeline/resume`, `POST /api/pipeline/stop` | Accions sobre tot el lot. Només es pot reprendre un lot en pausa; aturar no és posar en pausa. |
| `GET /api/audition`, `GET /api/dialogue` | `key`: identificador del pla. `start`: segons, zero per defecte. L’audició requereix `track` i retorna WAV. |
| `GET /api/report/history`, `GET /api/report/latest`, `GET /api/report/{id}` | Historial, últim informe o informe concret. No confonguis l’identificador de l’informe amb el del diagnòstic. |

- **Només al laboratori Rust (D016):** si el pla retorna `replacement_target` per a un vídeo local, `POST /api/pipeline/start` pot incloure’n l’identificador a `overwrite_ids` juntament amb `plan_id`. Sense inclusió explícita no se substitueix la font. No s’accepten rutes de destinació enviades pel client. Consulteu les restriccions de [laboratori](../../alchemy/README.md).

## Transmutator amb Python

Les seccions següents descriuen la referència Python. No pressuposis que les seves rutes o respostes són intercanviables amb les d’Alchemy.

API interna que consumeix Pipboy-Transfer. El contracte el defineixen [`src/web_server.py`](../../src/web_server.py) i [`client/src/lib/api.ts`](../../Pipboy-Transfer/client/src/lib/api.ts). El servidor serveix també el client estàtic al mateix origen. Per arrencar-lo només a loopback, segueix la [guia local](../guides/install-and-run.md).

## Configuració, escaneig i pla

- `GET /api/config`: retorna `paths`, `qbittorrent`, `radarr`, `sonarr`, `audio_priority` i `pipeline_selection`. La resposta pot contenir credencials: no en copiïs sortides, traces ni captures.
- `PUT /api/config`: rep un objecte JSON parcial amb aquests blocs. Escriu canvis a la configuració local i respon `200` amb `{"status":"ok"}`; un error de persistència retorna `500`.
- `POST /api/scan`: escaneja el staging i les fonts de torrents; retorna `files` (llista) i `count` (enter). Després d’escanejar, `pending` indica un element pendent d’importar i `done`, un element que ja és al staging.
- `POST /api/plan`: accepta `pipeline_selection` opcional i retorna `selection`, `audio_priority`, `services`, `video_items`, `music_summary` i `transfer_summary`. Pot llegir fitxers amb `ffprobe` i consultar Radarr/Sonarr si estan habilitats; no inicia la conversió.
- `POST /api/arr/test`: comprova Radarr o Sonarr. `service` ha de ser `radarr` o `sonarr`; en cas contrari, `400`. Es poden passar paràmetres de connexió o reutilitzar els desats.
- `POST /api/qbittorrent/test`: comprova el qBittorrent configurat o la configuració de connexió rebuda en un objecte JSON opcional.

`pipeline_selection` associa les categories `lidarr`, `tv-sonarr` i `radarr` a les claus booleanes `importar`, `convertir` i `enviar`.

## Execució i estat

- `POST /api/pipeline/start`: inicia una execució en segon pla. Admet `pipeline_selection`, `excluded_ids` (llista d’identificadors de títols que no es volen convertir) i `audio_plan` (mapa d’identificador a llista ordenada d’índexs enters de pista de HandBrake, des d’1). Reutilitza els identificadors retornats pel pla (`categoria:ruta_relativa` quan el fitxer és sota l’arrel configurada de la categoria). Respon amb l’estat o amb `409` si ja hi ha una execució activa.
- `POST /api/pipeline/stop`, `POST /api/pipeline/pause` i `POST /api/pipeline/resume`: sol·liciten aturada, pausa i represa. Retornen l’estat actual, o `409` si no s’hi pot aplicar la transició.
- `POST /api/pipeline/reorder`: rep `ordered_ids`, una llista de cadenes amb identificadors dels elements de conversió pendents, i retorna l’estat actualitzat.
- `GET /api/status`: retorna l’estat compartit amb la interfície web, amb `files`, `files_count`, `current_file`, `current_progress` (percentatge), `current_eta`, `last_error` i `results`. `pipeline` és `idle`, `running`, `paused`, `stopping`, `completed`, `stopped` o `error`; `phase` és `null`, `extract`, `transform` o `load`.

## Informes

- `GET /api/report/latest`: últim informe disponible; `404` si no n’hi ha. En Rust, `original_size` es captura abans de convertir o substituir el fitxer. Si la font és un directori, la mida desconeguda és `null`, no la mida de l’entrada del directori. `total_original_size` inclou totes les fonts de mida coneguda. `space_saved` i `compression_ratio` només comparen parelles reeixides amb les dues mides conegudes i no baixen de zero. Són diferències de mida multimèdia, no espai alliberat al disc.
- `GET /api/report/history?limit=20`: retorna `reports`, amb les metadades dels informes. `limit` és enter, per defecte 20, limitat a l’interval 1–100.
- `GET /api/report/{report_id}`: informe per identificador retornat a l’historial; `404` si no existeix.

## Notes d’ús

L’API no és una interfície pública versionada. No té el model d’autenticació necessari per exposar-la a la LAN o a Internet. Treballa només en loopback i en un entorn local de confiança; no facis servir les rutes d’escriptura o de comprovació d’integracions contra configuracions reals durant les proves de documentació.

## Discs i audició

`POST /api/plan` afegeix `disc_errors` i una `fingerprint` a cada vídeo. Cada muntatge té un identificador propi i `disc` (`id` de la font, `playlist` de referència, `playlists` amb totes les variants compatibles inclosa la de referència, `duration` en segons, `clips`, `chapters`, `group` i `hdr`). La coincidència de grup no certifica que dues edicions siguin idèntiques.

- `GET /api/audition?key=…&track=1&start=0`: fragment WAV; `key` és l’`id` del vídeo del pla, `track` comença a 1 i `start` s’expressa en segons.
- `GET /api/dialogue?key=…&start=0`: llista `times` de marques temporals orientatives; pot ser buida. No s’incorporen subtítols a la sortida.
- `POST /api/pipeline/start`: `disc_editions` associa cada identificador escollit a una etiqueta d’edició. Cal aportar també `audio_plan` per a cada muntatge triat. Si no hi ha mapa d’edicions no es processa cap disc. Si l’etiqueta és buida s’utilitza el número de playlist. Un pla obsolet o una selecció invàlida de disc retorna `409`; torna a generar el pla i revisa la selecció.
