# Provar el primer lot amb Alchemy a Arch Linux

Objectiu: convertir un vídeo de prova sense serveis externs i comprovar que l’original no ha canviat. Utilitza un compte nou, sense cap pilot anterior, en una xarxa de confiança. La web escolta a totes les interfícies al port `1313`, sense autenticació ni TLS.

## Comprovar la instal·lació

1. A GitLab, obre **4Xlabs Alchemy → Releases → `v0.1.0-beta.1-arch.3`**. Segueix la [guia de verificació i instal·lació](../../alchemy/BETA.md). Si ja tens un pilot privat, no hi executis `init`: segueix el [procediment d’actualització](alchemy-pilot.md#actualitzar-una-còpia-privada-del-pilot).
2. Comprova la versió i les eines amb el compte del servei:

   ```bash
   4xlabs-alchemy --version
   4xlabs-alchemy doctor
   ```

   Sortida del paquet Arch `0.1.0.beta1-3`:

   ```text
   4xlabs-alchemy 0.1.0-beta.1
   ffprobe -version: OK
   ffmpeg -encoders: OK
   ffmpeg -filters: OK
   ```

3. Obre `http://127.0.0.1:1313`. En mode directe només cal **Convertir**. La captura mostra l’alternativa amb còpies locals activades: no cal activar-les per fer aquesta prova.

![Inici de la beta amb les tres fases de Sèries seleccionades en el mode de còpies locals](../screenshots/02-alchemy-home.png)

## Convertir sense alterar la font

1. Amb les carpetes creades per `init`, genera una mostra de deu segons. `-n` evita sobreescriure una mostra anterior. Mantén el mateix terminal per comprovar la suma al final.

   ```bash
   cd "$HOME/Alchemy-Beta" || exit 1
   src=Entrada/radarr/prova.mkv
   ffmpeg -v error -n -f lavfi -i testsrc2=size=640x360:rate=25 \
     -f lavfi -i sine=frequency=440:sample_rate=48000 -t 10 \
     -c:v libx264 -c:a aac -metadata:s:a:0 language=cat "$src" &&
   original=$(sha256sum "$src")
   ```

2. Selecciona **Pel·lícules → Convertir → Next**. Revisa la pista catalana. Si no es pot confirmar la versió original, obre l’avís i confirma la selecció si és correcta. El filtre **Per revisar** només canvia la vista.
3. Inicia el lot. Quan acabi, obre l’informe, comprova que no hi ha errors i reprodueix el resultat. Has de veure el patró de prova i sentir un to continu.
4. Confirma la integritat de l’entrada i localitza el resultat:

   ```bash
   printf '%s\n' "$original" | sha256sum -c -
   find Lliurament/radarr -type f -name '*.mp4' -print
   ```

   Sortida obtinguda en mode directe amb el paquet de la revisió 3:

   ```text
   Entrada/radarr/prova.mkv: OK
   Lliurament/radarr/prova.mp4
   ```

   La comprovació de la suma només valida l’entrada. La prova també va descodificar l’MP4 sencer i va identificar vídeo H.264 i una pista AAC etiquetada `cat`. El to és sintètic: no demostra reconeixement de llengua ni qualitat de doblatge.

## Resolució d’incidències

- **No apareix la font:** comprova que Origen apunta a `Entrada`, no a `Entrada/radarr`, i que el compte del servei pot llegir la mostra.
- **La sortida ja existeix:** no l’esborris ni activis la substitució. Revisa l’informe anterior i repeteix la prova amb un nom nou.
- **La web indica «Alfa»:** és un rètol antic de la revisió 2. Contrasta el binari del servei amb la versió de la primera secció.
- **La suma no coincideix o la conversió falla:** atura les proves i consulta el [diagnòstic del lot](alchemy-pilot.md#diagnòstic-dun-lot). No comparteixis registres sense revisar-los.
