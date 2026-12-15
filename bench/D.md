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

## D3 · SDR contra HandBrakeCLI

Executa `smoke.py` amb `ALCHEMY_COMPARE=4Xmovie` i després `ALCHEMY_COMPARE=4Xseries`. FFV1 640×360 progressiu sense etiquetes de color, 25 fps, 6 s, dos AC3. Mateixa font per parella. Tots dos motors produeixen 180 fotogrames a 30 fps, SAR 1:1, perfil i nivell previstos. SSIM entre sortides (no contra la font): 0,966258 i 0,962101. Bytes HandBrake/candidat: 814039/801426 i 620782/637434. HandBrake assigna matriu SMPTE 170M, transferència BT.709 i primàries BT.470BG; el candidat deixa els tres camps sense indicar. **Diferència oberta**: no adoptar una regla de color universal a partir d’aquesta mostra. Falten contingut entrellaçat, anamòrfic, bandes variables i revisió visual.

### Actualització D3 · etiquetes de color SDR

`python3 alchemy/compare_color.py /ruta/binari /ruta/client /ruta/presets.json` compara el candidat per HTTP amb HandBrakeCLI. Resultat: 24/24 coincidències de primàries, transferència, matriu i rang amb `4Xmovie`. Per a 640×360, 720×480, 720×576, 960×540 i 1024×576, matriu SMPTE 170M; primàries BT.470BG a 25 fps i SMPTE 170M a 30000/1001 i 24000/1001. Per a 1280×720, 1920×1080 i 3840×2160, matriu i primàries BT.709. Transferència BT.709 i rang TV en tots els casos. El motor limita la inferència a aquestes combinacions YUV420P de 8 bits sense cap de les tres etiquetes de color, després de descartar indicis HDR. El pla ho avisa i es verifica abans de publicar. No implica identitat visual SDR. La regressió HDR es manté en 96/96 fotogrames.

## D4 · HDR

`ALCHEMY_TEST_PRESETS=/ruta/presets.json cargo test --locked` des d’`alchemy/`: dos perfils × PQ i HLG (10 bits BT.2020), quatre sortides descodificades. Comprovats BT.709 en matriu, transferència i primàries, H.264 YUV420P, durada amb desviació inferior a 250 ms, AAC estèreo i ordre. Rebuig DV5 comprovat sobre metadades simulades, no un flux Dolby Vision. La senyalització no avala la fidelitat visual del mapatge tonal.

### Regressió D017 · imatge UHD descodificada

Des de l’arrel, amb l’entorn de proves Python de referència: `python alchemy/compare_hdr.py /ruta/binari /ruta/client /ruta/presets.json`. Extreu només `src/` de `a8eea32` en un entorn temporal. Compara els hash de cada fotograma i els temps de presentació contra la ruta Hable de l’alfa. Mostres sintètiques UHD de 10 bits BT.2020 a 24 fps: PQ i HLG, cadascuna amb 4Xmovie (1080p) i 4Xseries (720p). 24/24 coincidències en cada cas, BT.709 i rang TV verificats. Són patrons de prova, no una validació perceptiva de material cinematogràfic ni de tots els retalls, pics de llum o metadades dinàmiques.

## D5 · Àudio

Sobre la mostra D3, en ambdós perfils, les pistes descodificades corresponen als tons esperats (cat 880 Hz, spa 440 Hz, desviació inferior a 1 Hz), inici a 0. HandBrake conserva l’AC3 mono com a AAC mono malgrat `--mixdown stereo`; el candidat força AAC estèreo. Durada d’àudio 6,013991 contra 6,000000 s. RMS després de reduir a mono a 48 kHz entre els segons 1 i 4: −17,275/−17,276 contra −20,285 dBFS. Això no mesura sonoritat percebuda ni equivalència del DRC. No compensar el guany globalment. Falta comparar veu, mescles multicanal i sincronització amb marques temporals. VO: proves de metadades explícites, font desconeguda i parser simulat a `alchemy/`.

### Actualització D017

La VO confirmada només disponible en mono conserva un canal AAC. La decisió es pren per pista de la font i es verifica en l’ordre final, també amb reordenació manual. No es confonen comentaris estèreo amb alternatives de la VO i no es dedueix la llengua original dels canals. La resta de pistes segueixen el perfil. La prova `ALCHEMY_MOCK=1 ALCHEMY_COMPARE=4Xseries` de `smoke.py` comprova l’excepció amb la VO identificada pel simulador.

## D6 · Disc positiu

`python3 bench/disc_fixture.py /ruta/nova /ruta/tsmuxer` (tsMuxer `c6b1186`, només per a proves). ISO i carpeta BDMV sense xifrar: 181,042 s, playlist 0, vídeo 4113, AC3 spa 4352 i cat 4353. Lectura amb libbluray, remux per PID i descodificació sencera superats en tots dos formats. Avís de libbluray al primer paquet (SPN 0); la mostra curta de 6 s es pot catalogar però FFmpeg no hi troba cap playlist utilitzable. FFprobe no ha indicat les llengües al transport: cal conservar-les des de la playlist. No acredita discs comercials ni variants complexes.

## D8 · Dictamen de migració

C2 continua com a motor experimental. **No substituir l’alfa**: els resultats de D3 i D5 no són equivalents. D017 resol la política de VO només disponible en mono; no canvia globalment els doblatges. Mantenir l’ordre explícit, el guany dels presets i la verificació estricta. No activar la substitució D016 sobre dades reals. Les proves de disc, control i HDR no substitueixen una revisió de reproducció directa i qualitat per l’operador.

## D7 · Control del procés extern

`python3 bench/control.py` a Linux: comprovat progrés de `out_time_us`, pausa estable, represa i disminució del temps de mèdia pendent, cancel·lació del grup, retirada del parcial, error ENOSPC real amb el dispositiu `/dev/full`, reexecució completa, descodificació i publicació. No s’ha omplert un disc ni provat una caiguda elèctrica. La precisió de l’ETA de la interfície i la recuperació persistent del producte requereixen proves separades.
