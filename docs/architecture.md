# Arquitectura de 4Xlabs Alchemy i de l’alfa de referència

## Pilot Alchemy · C2

El [client React](../Pipboy-Transfer/client/src/) i l’API Axum es serveixen des del mateix origen. [Alchemy](../alchemy/src/web.rs) coordina configuració, pla, audició, proveïdors, cua i informes. [Transmutator](../alchemy/src/engine.rs) aplica els perfils amb FFmpeg extern; no decideix quina integració proveeix metadades. FFprobe i el lector de discs aporten la informació de les fonts.

La regla de producte és automatitzar les decisions conegudes i permetre revisar les excepcions. L’ordre preferit és català, castellà i versió original, sense duplicats ni inferir la VO per eliminació. Les integracions són opcionals. El lliurament a una carpeta de biblioteca no requereix una API de Plex. El JSON de HandBrake defineix el perfil, no una garantia d’equivalència entre codificadors.

```text
Origen → pla → revisió de pistes i edicions
  Directe:       conversió → temporal al destí → verificació → publicació
  Còpia local:   importació → conversió i verificació → lliurament
  Si escau:      comprovant de lliurament → confirmació a qBittorrent
```

En mode directe, el pla llegeix la categoria a l’origen i publica al destí. S’ometen les còpies de transport; s’utilitzen els mateixos perfils i controls de verificació. Es conserva el temporal de publicació al destí i, si cal, el remux de disc. No es decideix el mode pel tipus de muntatge.

El [planificador](../alchemy/src/jobs.rs) solapa una importació, una o més conversions i un lliurament. Les cues passen referències a còpies verificades, no dades multimèdia en memòria. El pressupost temporal mesura la carpeta de treball i reserva bytes per a la importació, la sortida i el lliurament. Quan no hi ha marge, deixa drenar la cua; si no pot alliberar espai amb els treballs actius, rebutja l’entrada sense purgar fitxers. La conversió d’una còpia local no torna a consultar l’origen. L’enviament cedeix temps entre blocs quan coincideix amb una importació; és una preferència, no una garantia d’ample de banda. Pausa i aturada afecten les tres fases. L’estat XDG conserva informes i comprovants de recategorització pendents. Les còpies gestionades d’un lliurament confirmat es retiren després de verificar el destí. Els treballs interromputs o sense lliurament romanen disponibles; una cua avortada no es reprèn automàticament.

El [llançador](../alchemy/pilot.sh) prepara les carpetes durant la inicialització. A cada arrencada espera els muntatges declarats que corresponen a les rutes actives abans de servir la web. Un procés auxiliar del mateix usuari consulta systemd i rep els canvis d’arrencada per un sòcol Unix. El servei continua disponible sense navegador. La LAN del pilot no proporciona autenticació ni TLS. Vegeu [operació i diagnòstic](guides/alchemy-pilot.md).

El [mòdul de metadades](guides/metadata-review.md) comparteix la lògica d’inspecció entre la CLI i l’API de revisió, fora de la cua de Transmutator. L’API només publica canvis aprovats amb la cua de conversió en repòs; per defecte ho permet des del mateix PC i la LAN requereix una habilitació explícita. La CLI comparteix el motor d’aplicació i també pot preparar còpies de prova sense substituir originals.

## Alfa de referència · Python

Les seccions següents descriuen l’alfa anterior, no el servei Rust.

```mermaid
flowchart LR
    Browser[Navegador local] --> Web[FastAPI: SPA i API REST]
    Web --> Runner[PipelineRunner]
    TUI[TUI Textual] --> Core
    Runner --> Core[Detecció, transferència, conversió i informes]
    Core --> Media[Origen, staging, sortida i biblioteca]
    Runner --> Qbt[qBittorrent opcional]
    Web --> Arr[Metadades Radarr i Sonarr opcionals]
```

## Components

- [`src/web_server.py`](../src/web_server.py) serveix l’API i el build estàtic del client React, a `Pipboy-Transfer/dist/public`. Les rutes web del client retornen `index.html`; el client crida l’API del mateix origen.
- [`src/runtime_pipeline.py`](../src/runtime_pipeline.py) construeix el pla i coordina una execució web alhora per procés. Manté l’estat actiu en memòria i desa els informes del web al disc. El pla previ inspecciona el lot, però no reserva els fitxers: l’arrencada torna a escanejar.
- [`src/app.py`](../src/app.py) orquestra la TUI per separat; comparteix peces de detecció, còpia, conversió i informes, però no el mateix estat d’execució ni tot el contracte del web.
- [`src/report.py`](../src/report.py) comparteix dades i exportació Markdown i JSON sense importar la TUI. [`src/report_tui.py`](../src/report_tui.py) construeix la vista de terminal i comparteix amb els widgets la paleta i les funcions de text de [`src/report_style.py`](../src/report_style.py).
- [`src/pipeline.py`](../src/pipeline.py), [`src/converter.py`](../src/converter.py) i [`src/audio_tracks.py`](../src/audio_tracks.py) s’encarreguen de les transferències, els subprocessos de conversió i l’anàlisi de pistes. [`src/config.py`](../src/config.py) llegeix la configuració local.

## Flux i efectes sobre els fitxers

1. **Importar** copia l’origen al staging local. El fitxer d’origen es conserva per al *seeding*.
2. **Convertir** llegeix del staging i escriu a la sortida. El vídeo es processa amb HandBrake i presets, excepte les fonts HDR, que passen per un sol ffmpeg amb tone mapping a SDR ([`src/hdr.py`](../src/hdr.py)); el perfil de l’exemple apunta a 1080p, però el preset determina la conversió efectiva. La música sense pèrdua compatible es converteix amb FFmpeg (MP3 a 320 kbit/s amb els valors de l’exemple); els formats classificats com a compressió amb pèrdua es copien. Es poden eliminar còpies del staging després d’una conversió reeixida.
3. **Enviar** transfereix el resultat a la biblioteca i retira la còpia de sortida transferida. S’utilitza `rsync` si està disponible; altrament, es fan servir les operacions de còpia o moviment de Python. El lot no és una transacció: una aturada o un error pot deixar parts completades.

Radarr i Sonarr poden aportar metadades de versió original (`VO`) al pla web. Sense una correspondència útil, es consideren marques explícites al contenidor; no s’endevina la VO per descart. qBittorrent es pot configurar perquè canviï la categoria de torrents processats; això modifica l’estat del client i no s’ha de confondre amb l’esborrament de torrents.

## Límits de confiança

La interfície i l’API són locals i per a entorns de confiança. La configuració i els informes poden contenir informació privada, i algunes operacions canvien fitxers o estat. El desplegament admès no requereix cap servidor Express addicional. No facis córrer dues interfícies o instàncies sobre el mateix staging alhora.

## Discs al pla web

[`sources.py`](../src/sources.py) diferencia la font immutable (`Source`), el muntatge representat per una playlist de referència (`Title`) i la decisió de l’operador (`Job`). El catàleg en memòria vincula cada identificador del pla a una ruta descoberta; les peticions d’audició no accepten rutes. L’empremta combina ruta, dispositiu, inode, mida, mtime i ctime; per BDMV inclou les entrades de l’arbre. És un detector de canvis, no una comprovació criptogràfica del contingut.

La còpia general exclou ISO i BDMV. [`disc_jobs.py`](../src/disc_jobs.py) llegeix la font en origen i prepara un MKV local per edició, de manera seqüencial. El directori de treball és fora de les categories escanejades. El convertidor habitual escriu a una àrea privada; només quan té èxit es publica l’MP4 mitjançant un enllaç dur sense sobreescriptura. Requereix que el directori de sortida i l’àrea privada de sortida comparteixin sistema de fitxers amb suport d’enllaços durs. La neteja no rep la ruta original del disc.

En reprendre després d’una interrupció es tornen a generar els intermedis; no es reprèn una codificació al fotograma exacte. La següent feina elimina els temporals propis marcats sota bloqueig exclusiu. La recuperació del pla no equival a una ordre d’execució.

## Frontera Linux

`src/platform_ops.py` conserva el bloqueig exclusiu fins després de netejar els temporals, aïlla cada grup de processos controlat i publica amb un enllaç dur sense alternativa destructiva. `reader_command` diferencia l’intèrpret aïllat del binari congelat (`--bd-reader`). Només el lector carrega `libbluray.so.4` mitjançant `load_bluray`. Això no implica suport fora de Linux.
