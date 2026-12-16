# Registre de canvis

Tots els canvis notables del projecte es documenten aquí.

El format es basa en [Keep a Changelog](https://keepachangelog.com/en/1.0.0/).

## [Sense publicar]

## [0.1.0-beta.1-arch.3] — 2026-12-16

- Paquet Arch `0.1.0.beta1-3`. Sense canvis al motor ni als perfils.

- Corregit el rètol de la capçalera a «Alchemy · Beta» i renovades les captures. GitLab mostra `develop/alchemy` per defecte, sense modificar l’alfa de `main`.

- Guia de primera conversió, captures reals de la beta, contracte de la cua i distinció entre el paquet públic i el pilot.

- Recuperat el context històric de la selecció de fases i el pas de la TUI al control web a les [fites de desenvolupament](docs/history/milestones.md).

## [0.1.0-beta.1-arch.2] — 2026-12-16

- Revisió pública del paquet Arch amb verificació OpenPGP, crèdits, text LGPL 2.1, metadades d’Alchemy i favicon 4X. Retirada la captura de la plantilla. Motor sense canvis.

## [0.1.0-beta.1] — 2026-12-15

### Alchemy · beta tancada 1

- En recrear un lliurament idèntic, no es torna a demanar una recategorització ja confirmada.
- Paquet Arch x86-64 amb perfils JSON mínims, inicialització del servei d’usuari i guia de prova i reversió. El servei instal·lat per pacman executa els binaris del sistema.

- Llenguatge visual del pla: ambre per a revisió, vermell per a decisions i errors. Filtre de pendents i confirmació local sense bloquejar la cua. Distribució privada del paquet.

- Sèries: afegir o treure una pista en bloc, replicar la selecció ordenada, revisar excepcions i desfer l’última aplicació.

- Progrés del lot: fases en vertical amb comptadors i barres del mateix tema que el progrés global.

- qBittorrent: selecció de categories del client, avisos al resum i canvi verificat també en reenviar conversions antigues i completar torrents de carpeta.

- Flux directe per a noves instal·lacions i còpies locals opcionals per a NAS. Importació anticipada, conversió i lliurament independents amb comptadors i reenviament sense recodificar. Les configuracions amb temporals conserven el flux per lots.

- El pilot admet carpetes locals i muntades sense llistes prèvies ni reinici per afegir un destí.

- Nom MP4 editable per pista d’àudio seleccionada al pla. Es manté en reordenar les pistes.

- Diagnòstic JSONL descarregable per lot, amb detall per fitxer, nivell i retenció configurables. El resum distingeix creixement i estalvi sense comptar errors com a espai recuperat.

- Pilot Rust amb FFmpeg extern, perfils JSON HandBrake i revisió web d’àudios i edicions. Color HDR i VO mono segons D017.
- Tres rutes, selector del servidor i accés al resultat des de l’informe. Transferències verificades amb progrés, pausa i aturada. Límits de vídeo i música independents, canvi de color ajustat al nom visible i identificació de la suite i el motor.
- Prova i persistència de credencials per URL. Arrencada opcional des de Configuració, servei d’usuari i espera de volums. [Guia del pilot](docs/guides/alchemy-pilot.md).
- Sense substitució de l’alfa ni publicació de paquets de beta.

### Afegit

- **Tone mapping HDR→SDR** per a fonts HDR10/HLG: un sol ffmpeg (retall automàtic, escalat en llum lineal, tone mapping, BT.709, libx264 per CPU) amb els paràmetres del preset de HandBrake i un limitador d’àudio després del guany. Opcions `video.hdr_mode` i `video.hdr_tonemap`. Vegeu D005.
- El probe d’ffprobe llegeix ara la informació de color, el perfil Dolby Vision i la durada.

## [0.8.0] - 2026-02-06

### Afegit

- **Report final (Fase 3)**
  - Pantalla modal post-pipeline amb quadre d'èxits (fitxer, mida, estalvi, temps) i quadre d'errors.
  - Botó «Guardar Report» per exportar el report a `~/transmutator_report_YYYYMMDD_HHMMSS.md`.
  - Report TUI i export Markdown amb amplada dinàmica segons la mida del terminal.
- **Efectes CRT**
  - Tint phosphor (#4AEF98 4%) a la pantalla.
  - Marc de monitor (heavy border) al contenidor principal.
- **Countdown entre fases**
  - Resum amb categories alineades: Pel·lícules / Episodis / Cançons (i TOTAL).
  - Columnes numèriques alineades a la dreta.
- **Progrés HandBrake en temps real**
  - Suport per JSON multilínia (HandBrake 1.10+: «Progress: { ... }»).
  - Execució amb pseudo-TTY (Unix) per forçar line-buffering i rebre updates sense bloquejar.
  - Throttle d’actualitzacions UI: com a màxim cada 1 s o cada 1% per mantenir la conversió fluida.
  - Presets custom via `--preset-import-file` (config HandBrake).
  - Variable d’entorn `TRANSMUTATOR_DEBUG_HANDBRAKE=1` per escriure stdout/stderr a `handbrake_debug.log`.
- **Label de progrés (fase convertir)**
  - Format: nom | mida | % | ETA (nom truncat, sufix sempre visible).
  - Reserva mínima d’espai per al sufix perquè mida i ETA no es tallin.
- **Animació de transició**
  - Durada configurable (~9 s per defecte) abans del countdown.

### Canviat

- Parser de progrés HandBrake: accepta JSON per stderr; parser de text més permisiu (qualsevol línia amb %).
- Countdown de conversió: 10 s; animació pre-report ~9 s.

### Corregit

- Progrés durant la conversió no s’actualitzava perquè HandBrake envia JSON multilínia; ara s’acumulen línies fins a objecte complet.
- Barres de progrés per fitxer saltaven de 0% a 100% per buffering; mitigat amb pty i throttle.

---

[0.8.0]: https://github.com/4Xsample/transmutator/releases/tag/v0.8.0
