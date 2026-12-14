# Alchemy · Rust experimental

1. En un clon de prova, dins `alchemy/`, executa `cargo test --locked` i `cargo run --locked -- doctor`. Calen Rust, Cargo i FFmpeg/FFprobe del sistema. El diagnòstic ha de retornar `OK` per als codificadors i filtres necessaris.
2. Si falta una capacitat, revisa el paquet de la distribució. No instal·lis aquest desenvolupament damunt de l’alfa. No és una beta publicada. Usa només fonts descartables i configuració sintètica.

## Configuració

`4xlabs-alchemy paths` resol XDG, sense crear directoris. `import-config /ruta/exemple.yaml` crea `config.json` sense substituir res, només amb els camps admesos. No trasllada les credencials ni activa serveis. Comprova els camins, perfils i opcions no admeses abans d’utilitzar-ho. L’alfa no llegeix aquest fitxer. No utilitzis el mateix directori de treball que l’alfa.

## Presets

`4xlabs-alchemy import-presets /ruta/presets.json` conserva byte a byte el JSON HandBrake 72 al directori de dades XDG. No substitueix un document existent. Només s’ha provat el subconjunt de `4Xmovie` i `4Xseries`; acceptar l’estructura no implica equivalència. No executa cadenes d’opcions arbitràries. Les proves de conversió queden limitades a material descartable.

## Prova de transcodificació

`ALCHEMY_TEST_PRESETS=/ruta/presets.json cargo test --locked profiles_smoke` genera fonts SDR, PQ i HLG sintètiques de dues pistes, aplica els dos perfils i comprova les llengües i la senyalització SDR de la sortida HDR, a més d’una sortida MP3. Sense la variable no fa conversions. No és una prova de paritat visual. El candidat SDR utilitza `bwdif` condicional, `cropdetect` i `fps=30`, que no reprodueixen necessàriament `decomb`, el retall i l’alineació de HandBrake. El DRC del descodificador només s’aplica a AC3/EAC3 en SDR. HDR segueix la branca separada amb limitador. Manteniu-ho en proves amb mitjans descartables.
