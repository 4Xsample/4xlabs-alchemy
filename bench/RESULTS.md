# C4 · Resultats del banc comú — 2026-12-14

Els tres commits tenen el mateix pare `2e0cc24`. Les tres sèries han acabat amb èxit. Són proves de coordinació, no una decisió de migració. [Protocol](README.md) · [Dades individuals i empremtes](results.json).

| Treballador i commit | Instal·lat (bytes) | Arrencada (ms) | Conversió (s) | Pic RSS (MiB) | MP4 (bytes) |
| --- | ---: | ---: | ---: | ---: | ---: |
| C1 · `experiment/python-bundle` · `3e97d3e` | 174646719 | 214.157 | 1.1212 | 145.19 | 1047842 |
| C2 · `experiment/rust-external` · `edaac12` | 386312 | 1.355 | 0.9454 | 112.16 | 1047842 |
| C3 · `experiment/rust-native` · `7099ecf` | 357168 | 63.852 | 0.9529 | 88.45 | 1047842 |

Medianes de tres execucions de cada treballador, inclòs el mostreig del pic RSS del grup. No s’han aïllat els nuclis ni controlat les memòries cau; les diferències petites no acrediten un avantatge. Bytes regulars del directori, sense enllaços simbòlics ni dependències del sistema. **C1 inclou client i servidor web; C2 i C3 només el treballador.** No són mides de productes equivalents.

## Reproducció

1. En còpies separades dels commits indicats, segueix cada `bench/BUILD.md`. Entorn Linux x86-64, Python 3.14.9, PyInstaller 6.22.3, rustc 1.100.1, GCC 16.2.1, FFmpeg n9.1, libavcodec 63.24.100, libavformat 63.16.100, libavutil 61.19.100, x264 0.165.3222. A C1 s’ha emprat el client d’A2, sense canvis de frontend posteriors.
2. Per a cada executable, executa `python3 bench/run.py /ruta/al/worker --runs 3`. Per mesurar bytes, suma `stat().st_size` dels fitxers normals de `dist/worker` sense seguir enllaços. Consulta els límits del [protocol](README.md).
3. Des de C4 executa `python3 bench/compare.py /ruta/C1/worker /ruta/C2/worker /ruta/C3/worker`. La comprovació addicional executa C3 sense cap executable a `PATH`. Compara els SHA-256 per flux de `streamhash` tant codificat com descodificat, separats del SHA-256 del contenidor.

## Resultats i límits

- Les entrades coincideixen. Les nou conversions mesurades han superat les comprovacions de vídeo, durada, ordre i tons. A l’execució addicional els tres fluxos coincideixen tant codificats com descodificats. C1 i C2 generen el mateix MP4; el de C3 té la mateixa mida però una empremta diferent. Els hashes de flux no verifiquen totes les marques temporals ni les metadades del contenidor.
- Tots tres han superat pausa, represa, cancel·lació de grup, límit d’escriptura, retirada del parcial i reexecució completa. El control és del supervisor Linux. La falta d’espai al preflight es prova amb `free=0` simulat a `test_cancel_and_space`; el límit d’escriptura no equival a `ENOSPC` real.
- **C1:** intèrpret i mòduls inclosos, FFmpeg extern. Conserva el camí de la web. Sense Python a `PATH`, `/` i `/api/report/history` donen 200 en loopback. `--inspect` i `--bd-reader` rebutgen una carpeta buida. Falta validar una edició vàlida, l’historial entre actualitzacions i les dependències de cada plataforma.
- **C2:** Rust estàndard i FFmpeg extern. Cal distribuir o localitzar la CLI i mantenir els arguments i la interpretació del progrés; el treballador només delega el perfil fix.
- **C3:** Rust amb pont C i biblioteques compartides. No necessita la CLI per codificar. Cal mantenir l’ABI, la gestió dels buffers, l’intercalat i el buidatge. S’han comprovat també l’entrada truncada i el rebuig d’una sortida existent.

La fase D haurà de comparar amb el flux SDR de HandBrake i l’HDR de l’alfa, inclosos presets, color, sincronització, discs i recuperació. Ni la lectura positiva d’un disc empaquetat ni la substitució completa de l’alfa queden demostrades aquí.
