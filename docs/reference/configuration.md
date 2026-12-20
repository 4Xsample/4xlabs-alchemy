# Referència de configuració

Contrastat el 2026-12-16 amb el codi de la beta 1 i la referència Python. Els apartats a partir de «Transmutator» corresponen només a Python.

**Contingut**

1. [Alchemy amb Rust](#alchemy-amb-rust)
2. [Transmutator amb Python](#transmutator-amb-python)
3. [Fitxers i categories](#fitxers-i-categories)
4. [Vídeo, àudio i eines](#vídeo-àudio-i-eines)
5. [Integracions opcionals](#integracions-opcionals)
6. [Notes d’ús](#notes-dús)

## Alchemy amb Rust

Directori `4xlabs-alchemy` sota cada base XDG absoluta; alternatives `~/.config`, `~/.local/share`, `~/.local/state` i `~/.cache`. Consulta `4xlabs-alchemy paths` i la [guia del pilot](../guides/alchemy-pilot.md).

| Clau o fitxer | Comportament |
|---|---|
| `config.json` → `paths` | `torrent_base`: arrel de categories; `tmp_staging`: treball i `.processed` per categoria; `plex_destination`: destí local o muntat. No cal `output_base`. |
| `diagnostics.level` | `ERROR`, `WARN`, `INFO`, `DEBUG` (per defecte) o `TRACE`. Cada nivell inclou els anteriors. |
| `diagnostics.days` | Enter d’1 a 90; 14 per defecte. Caducitat per última escriptura sota `$XDG_STATE_HOME/4xlabs-alchemy/diagnostics`. Rotació de quatre segments de 4 MiB per pla, no un límit global. |
| `local_staging` | Booleà. `false` per defecte (directe); sense clau i amb `paths.tmp_staging` preexistent no buit, `true` per compatibilitat. Desactivar no esborra els temporals. |
| `staging_limit_gib` | Enter, 200 GiB per defecte. Compta els fitxers existents a la carpeta temporal i els temporals registrats en altres volums, i reserva els bytes necessaris abans de començar. Les operacions aturades o no verificades no es purguen per fer-hi lloc. |
| `concurrency.serial` | `true` per defecte: una conversió alhora. Les transferències tenen places independents. |
| `concurrency.video`, `concurrency.audio` | En paral·lel, enters d’1 a 16 per tipus. No són fils del còdec. |
| `ALCHEMY_HOST_PATHS=1` | Activat per `pilot.sh run`, independent de l’escolta LAN. Origen, temporals i destí admeten carpetes accessibles al compte del servei, locals o muntades. `sources` i `targets` ja no són necessaris. Les proves aïllades no activen aquest mode per defecte. |
| `web-credentials/` | Credencials privades per servei i URL, fora del JSON general. Les credencials gestionades per systemd tenen preferència. |
| Arrencada | Estat de `4xlabs-alchemy.service` a systemd d’usuari, no una clau de `config.json`. |

## Transmutator amb Python

A partir d’aquí es descriu la configuració de l’alfa. No copiïs el YAML a la configuració JSON d’Alchemy.

El punt de partida és [`config.example.yaml`](../../config.example.yaml). La configuració de la instal·lació és `$XDG_CONFIG_HOME/transmutator/config.yaml` o `~/.config/transmutator/config.yaml` si la variable no conté una ruta absoluta. `TRANSMUTATOR_CONFIG` permet indicar un fitxer absolut alternatiu i té prioritat. L’aplicació no llegeix el `config.yaml` de l’arrel del repo; consulta la [guia de migració](../guides/install-and-run.md#migrar-una-configuració-existent).

## Fitxers i categories

- `paths.torrent_base`, `paths.tmp_staging`, `paths.output_base`, `paths.plex_destination`: cadenes de ruta per a l’origen, el staging, la sortida convertida i la biblioteca. Les rutes admeten `~`. Usa directoris separats; prefereix el disc local per al staging i la sortida.
- `categories`: mapa de categoria interna a nom de directori d’origen. Les categories internes són `radarr` (pel·lícules), `tv-sonarr` (sèries) i `lidarr` (música).
- `pipeline_selection`: mapa opcional de les mateixes categories a les claus booleanes `importar`, `convertir` i `enviar`.
- Dins del staging, la subcarpeta és la categoria interna. Sota `output_base`, la sortida de pel·lícules és `radarr/` i la de sèries `sonarr/`; per a música, la sortida és `Music/` dins del **pare** d’`output_base`. El destí final de música és `Music/` sota `plex_destination`; el de vídeo és `plex_destination` mateix.

## Vídeo, àudio i eines

- `video.preset_movies`, `video.preset_series`: noms de presets de HandBrake; cal que els pugui trobar a la instal·lació o al fitxer de presets configurat. `video.target_resolution`: cadena de resolució objectiu (l’exemple fa servir `1080p`).
- `video.hdr_mode`: `tonemap` (per defecte) converteix les fonts HDR10/HLG a SDR BT.709 amb ffmpeg i x264 per CPU, fent servir els paràmetres del preset de HandBrake; `off` les deixa a HandBrake. `video.hdr_tonemap`: `hable` (per defecte), `mobius`, `reinhard` o `clip`. Cal un ffmpeg amb `zscale` (libzimg). Dolby Vision perfil 5 es rebutja amb un error.
- `audio.target_bitrate`, `audio.target_format`: cadenes de taxa i format de conversió d’àudio; l’exemple configura `320k` (320 kbit/s) i `mp3`. `audio.priority`: llista ordenada per al pla web; els valors inicials són `cat`, `spa`, `vo`.
- `tools.handbrake_cli`, `tools.ffmpeg`, `tools.ffprobe`: noms d’executables al `PATH` o rutes. `tools.handbrake_presets_path`: ruta al fitxer JSON de presets de HandBrake.

## Integracions opcionals

- `qbittorrent.enabled` i `qbittorrent.modify_torrent_category`: booleans. L’exemple els deixa desactivats. Si `qbittorrent.host` és present, l’URL efectiva es forma amb `host` i `port` (enter); si `host` és buit, es pot deduir a partir d’`url`. `processed_category` és la categoria de destinació, no una ordre per eliminar torrents.
- `radarr.enabled`, `sonarr.enabled`: booleans. Cada bloc té una `url` i una `api_key`. Si el camp corresponent és buit, la càrrega pot consultar `RADARR_URL`/`RADARR_API_KEY` o `SONARR_URL`/`SONARR_API_KEY`. Això no evita que l’API local retorni la configuració efectiva. Els endpoints externs es recullen a [Fonts](../SOURCES.md) (consulta: 2026-12-01).

## Notes d’ús

Conserva el fitxer de configuració amb permisos `0600` i no el comparteixis. Evita credencials i connexions de viu en proves. La web encara desa informes Markdown i JSON a `reports/`; l’exportació Markdown de la TUI usa el directori personal. Tracta els informes com a dades privades.
