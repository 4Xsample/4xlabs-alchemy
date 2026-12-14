# Alchemy · Rust experimental

1. En un clon de prova, dins `alchemy/`, executa `cargo test --locked` i `cargo run --locked -- doctor`. Calen Rust, Cargo i FFmpeg/FFprobe del sistema. El diagnòstic ha de retornar `OK` per als codificadors i filtres necessaris.
2. Si falta una capacitat, revisa el paquet de la distribució. No instal·lis aquest desenvolupament damunt de l’alfa. No és una beta publicada. Usa només fonts descartables i configuració sintètica.

## Configuració

`4xlabs-alchemy paths` resol XDG, sense crear directoris. `import-config /ruta/exemple.yaml` crea `config.json` sense substituir res, només amb els camps admesos. No trasllada les credencials ni activa serveis. Comprova els camins, perfils i opcions no admeses abans d’utilitzar-ho. L’alfa no llegeix aquest fitxer. No utilitzis el mateix directori de treball que l’alfa.
