# D · Validació de la migració

## D1 · Treballadors equivalents

Amb PyInstaller 6.22.3 en un entorn buit, Python 3.14.9, Rust 1.100.1 i FFmpeg 9.1, executa `bash bench/dependencies.sh` amb l’historial dels experiments disponible. S’exclouen la web i el lector en tots dos casos. Tres conversions per treballador, mateix SHA-256 dels MP4 i controls del supervisor superats. No són mesures del producte final.

| CLI | bytes instal·lats sense FFmpeg | arrencada mediana (ms) | conversió mediana (s) |
| --- | ---: | ---: | ---: |
| C1 reduït | 140189963 | 63,975 | 0,9458 |
| C2 | 386312 | 1,423 | 0,9302 |

- Execució C2: binari Rust i FFmpeg/FFprobe del sistema. Confirmats localment libx264, AAC, libmp3lame, cropdetect, bwdif, zscale, tonemap, alimiter i protocol bluray de totes dues eines. Discs: cal també libbluray ABI 4.
- Compilació: Rust i Cargo, Node.js i npm per al client. Python i HandBrake són eines de referència, no requisits del motor objectiu. Manteniment: revisar dependències Cargo i npm, compatibilitat de la CLI i llicències. No empaquetar FFmpeg. Les capacitats d’una instal·lació no garanteixen les d’altres distribucions.
