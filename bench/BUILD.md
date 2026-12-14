# C3 · Rust i biblioteques natives

1. En Linux x86-64 amb `/proc`, Rust 1.100.1, compilador C, pkg-config i capçaleres FFmpeg 9.1, executa `bash bench/build.sh`. Requereix libavformat, libavcodec i libavutil compartides amb libx264 i AAC. No s’invoca la CLI des del treballador.
2. Executa `python3 bench/run.py dist/worker/worker`. El banc utilitza FFmpeg i ffprobe externs per a les fonts i comprovacions, com a C1 i C2.

Rust obre els fitxers, controla el temps, intercala els fotogrames i blocs PCM i allibera el multiplexor. El pont C aïlla els camps ABI, copia els plans i utilitza els codificadors i el muxer natius. Només s’admet el perfil fix de C0. No és un transcodificador general ni inclou la web o el lector.
