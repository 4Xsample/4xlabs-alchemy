# C0 · Banc de coordinació Linux

1. Des del mateix commit de base, construeix cada branca `experiment/*` aïlladament segons el seu `bench/BUILD.md`. No executis els prototips sobre dades reals. Són treballadors de prova, no productes instal·lables.
2. Amb Python 3.14 sense `-O`, FFmpeg i ffprobe 9.1 a `PATH`, executa `python3 bench/run.py /ruta/al/binari --runs 3`. L’entrada, la configuració i les sortides viuen en un directori temporal. Verifica que els tres hashes d’entrada coincideixin entre branques. Per mesurar la mida suma els bytes dels fitxers del directori distribuïble, sense comptar biblioteques del sistema.
3. Espera un JSON amb temps, RSS de grup, mida, hashes i controls. Un error o temps excedit invalida la sèrie. Conserva els resultats separats dels binaris. Compara medianes, no una única execució.

## Contracte

El treballador `--ready` entra i surt sense codificar. Sense arguments llegeix 8 s de vídeo cru YUV420p 640×360 a 25 fps i dos PCM f32le estèreo a 48 kHz. Escriu `partial.mp4` exclusivament al directori temporal i emet `progress=end` només si acaba correctament. `ffmpeg.args` fixa l’ordre, libx264 medium CRF 23 amb dos fils i AAC 160 kbit/s per pista. El banc valida amb ffprobe la durada, 200 fotogrames i etiquetes i descodifica un segon per identificar els tons català (440 Hz) i castellà (880 Hz). Només publica el resultat verificat amb un enllaç dur. No hi ha serveis externs de mèdia.

## Límits

El supervisor Linux mesura rellotge de paret i suma RSS de `/proc` cada 15 ms més el cost de mostreig; pot duplicar pàgines compartides i perdre pics. Mesura `--ready` incloent la sortida, no el temps fins al primer fotograma. Atura el grup durant l’escriptura, verifica la pausa, reprèn, comprova creixement i cancel·la. En una altra execució imposa un límit de fitxer de 64 KiB (`RLIMIT_FSIZE`, no un volum ple). Elimina parcials i torna a començar des de zero. Són controls del supervisor, no recuperació interna del motor. El banc no acredita paritat amb HandBrake, HDR, discs ni integracions. No facis servir els resultats per decidir una migració sense la fase D.

[Resultats de les tres branques i reproducció de la comparació](RESULTS.md).
