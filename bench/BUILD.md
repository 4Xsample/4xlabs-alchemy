# C1 · Python congelat

1. En una còpia temporal neta amb Python 3.14 executa `./setup_venv.sh --web` i `venv/bin/python -m pip install PyInstaller==6.22.3`. Construeix el client com a A2 o copia només `Pipboy-Transfer/dist/public` del paquet verificat.
2. Executa `bash bench/build.sh` i `python3 bench/run.py dist/worker/worker`. La distribució és tota la carpeta `dist/worker/`, no únicament l’executable. Cal FFmpeg extern; no cal un intèrpret Python per executar el treballador. El banc sí que n’utilitza un.
3. En una còpia descartable amb `HOME` buit i `TRANSMUTATOR_CONFIG` sintètic absolut, comprova `dist/worker/worker --web` en loopback amb port efímer i `--inspect` amb una carpeta de prova. `--bd-reader` és el subprocés intern. El lector necessita libbluray ABI 4. No migris informes al directori del paquet: la persistència i actualització del paquet queden pendents.
