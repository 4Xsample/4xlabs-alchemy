# D · Validació de la migració

## D1 · Treballadors equivalents

Amb PyInstaller 6.22.3 en un entorn buit, Python 3.14.9, Rust 1.100.1 i FFmpeg 9.1, executa `bash bench/dependencies.sh` amb l’historial dels experiments disponible. S’exclouen la web i el lector en tots dos casos. Tres conversions per treballador, mateix SHA-256 dels MP4 i controls del supervisor superats. No són mesures del producte final.

| CLI | bytes instal·lats sense FFmpeg | arrencada mediana (ms) | conversió mediana (s) |
| --- | ---: | ---: | ---: |
| C1 reduït | 140189963 | 63,975 | 0,9458 |
| C2 | 386312 | 1,423 | 0,9302 |

- Execució C2: binari Rust i FFmpeg/FFprobe del sistema. Confirmats localment libx264, AAC, libmp3lame, cropdetect, bwdif, zscale, tonemap, alimiter i protocol bluray de totes dues eines. Discs: cal també libbluray ABI 4.
- Compilació: Rust i Cargo, Node.js i npm per al client. Python i HandBrake són eines de referència, no requisits del motor objectiu. Manteniment: revisar dependències Cargo i npm, compatibilitat de la CLI i llicències. No empaquetar FFmpeg. Les capacitats d’una instal·lació no garanteixen les d’altres distribucions.

## D2 · Correspondència del JSON HandBrake 72

| Camp | 4Xmovie | 4Xseries | Candidat |
|---|---|---|---|
| MP4, x264 slow, RF | 22 | 26 | `-crf`, `-preset slow` |
| Perfil / nivell / tune | high 4.1, buit | main 3.1, fastdecode | `-profile:v`, `-level:v`, `-tune` només si correspon |
| Màxim sense ampliar | 1920×1080 | 1280×720 | Lanczos, parell; PAR automàtic no demostrat |
| SDR 30 CFR, decomb, retall automàtic | igual | igual | `fps`, `bwdif` condicional i `cropdetect`: aproximacions |
| AAC estèreo, freqüència auto | 160 kb/s | 160 kb/s | per pista, guany 3,8 dB, DRC 1,9 només AC3/EAC3 SDR; mescla i DRC no equivalents per definició |
| Capítols, AlignAVStart | sí | sí | mapatge de capítols; sense reproducció explícita de l’alineació |

HDR segueix una ruta diferent, no una traducció del CFR SDR. Subtítols exclosos per política. No s’assumeix compatibilitat de camps arbitraris ni de versions noves. `alchemy/src/profiles.rs` comprova un subconjunt, no tots els camps possibles.

## D6 · Disc positiu

`python3 bench/disc_fixture.py /ruta/nova /ruta/tsmuxer` (tsMuxer `c6b1186`, només per a proves). ISO i carpeta BDMV sense xifrar: 181,042 s, playlist 0, vídeo 4113, AC3 spa 4352 i cat 4353. Lectura amb libbluray, remux per PID i descodificació sencera superats en tots dos formats. Avís de libbluray al primer paquet (SPN 0); la mostra curta de 6 s es pot catalogar però FFmpeg no hi troba cap playlist utilitzable. FFprobe no ha indicat les llengües al transport: cal conservar-les des de la playlist. No acredita discs comercials ni variants complexes.

## D7 · Control del procés extern

`python3 bench/control.py` a Linux: comprovat progrés de `out_time_us`, pausa estable, represa i disminució del temps de mèdia pendent, cancel·lació del grup, retirada del parcial, error ENOSPC real amb el dispositiu `/dev/full`, reexecució completa, descodificació i publicació. No s’ha omplert un disc ni provat una caiguda elèctrica. La precisió de l’ETA de la interfície i la recuperació persistent del producte requereixen proves separades.
