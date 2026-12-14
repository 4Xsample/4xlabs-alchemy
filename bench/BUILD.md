# C2 · Rust i FFmpeg extern

1. Amb Rust 1.100.1, executa `mkdir -p dist/worker` i `rustc --edition 2024 -O -C strip=symbols bench/worker.rs -o dist/worker/worker`. No hi ha dependències Cargo. Cal FFmpeg a `PATH`; els arguments de C0 s’inclouen al binari.
2. Executa `python3 bench/run.py dist/worker/worker`. El procés Rust espera el fill i propaga la fallada; el supervisor controla el grup. La mida exclou FFmpeg i les biblioteques del sistema. És només el treballador audiovisual: no inclou web ni lector.
