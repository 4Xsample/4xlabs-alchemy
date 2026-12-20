# Context de treball de 4Xlabs Alchemy

## Per reprendre la feina

GitLab, projecte `rossell_j/4xlabs-alchemy`. Crea una branca curta des de `origin/develop/alchemy`. `main` conserva Transmutator Python, no la beta. Llegeix [AGENTS.md](../AGENTS.md), l’[arquitectura](architecture.md), les [decisions](decision-log.md) i la [guia del pilot](guides/alchemy-pilot.md). No cal recuperar cap clon antic ni cap nota de sessió per treballar-hi.

## Estat verificat · 2026-12-16

- **Distribució:** beta tancada amb descàrrega pública (D029). L’etiqueta `v0.1.0-beta.1-arch.3` identifica la revisió 3. El paquet Arch `0.1.0.beta1-3` conté l’aplicació `0.1.0-beta.1`. La [guia de verificació](../alchemy/BETA.md) explica com autenticar el binari. La signatura autentica el paquet, no la guia externa. Publicació i activació d’un pilot són operacions diferents.
- **Interfície:** la revisió 3 identifica «Alchemy · Beta» a la capçalera. La revisió 2 conserva el rètol antic «Alchemy · Alfa».
- **Validació:** instal·lació i retirada en Arch net, diagnòstic, prova web i revisió de vuit episodis sintètics. Vegeu [primera prova](guides/alchemy-first-run.md), [crèdits](../alchemy/CREDITS.md) i [criteris originals](history/validation-plan.md). La descàrrega pública no acredita paritat audiovisual ni substitueix els criteris de pas a `main`.

- **Flux de treball (D023–D025):** directe o tres cues amb còpies locals. La prova d’indisponibilitat retira les carpetes d’origen i destí, completa tres conversions locals i reenvia sense recodificar. La recategorització admet arrels diferents, lots i reenviaments anteriors amb original local. Prova reproduïble: `ALCHEMY_MOCK=1 ALCHEMY_PACK=1` amb `alchemy/smoke.py`. El lot interromput no es reprèn sol.

- **Diagnòstic del pilot (D021):** informe amb mides comparables i registre per lot. Cal reproduir els incidents de mida amb les noves traces abans de modificar perfils o toleràncies. La prova sintètica de durada verifica el rebuig, no explica per si sola els casos reals.

- **A–C:** dependències separades, fronteres de plataforma identificades i [comparativa de motors](../bench/RESULTS.md). C2 adoptat: Rust amb FFmpeg i FFprobe del sistema. El JSON HandBrake és el format dels perfils, no una garantia d’equivalència. No es migra la TUI.
- **D:** [validació](../bench/D.md) oberta. Preservar el color HDR de la referència, no confondre UHD amb HDR i mantenir la VO mono quan és l’única disponible. La revisió perceptiva i la reproducció directa de peces completes encara compten.
- **E:** pilot d’usuari independent, web en xarxa de confiança, tres rutes, selecció de pistes i edicions, credencials per URL, controls de cua, concurrència i informes. L’arrencada automàtica és opcional. [Evidència i condicions d’E25](../bench/E.md). No s’ha migrat l’historial de l’alfa. La distribució del binari està autoritzada; exposar el servei a Internet, no.

## Mòdul de metadades · branca de treball

La [revisió de metadades](guides/metadata-review.md) té auditoria independent, lectura de NFO, escolta, exportació i aplicació de lots aprovats amb còpia de retorn. Transmutator comparteix la política de noms de pistes i només escriu títols editorials amb identificació inequívoca d’Arr. La generació de torrents no forma part del mòdul.

## Següent increment i criteri de sortida

1. Repetir la primera prova en un segon entorn Arch amb un compte nou. Registrar versió, resultat de `doctor`, mode de treball i comprovació de la sortida. Acceptació: l’original conserva la suma, la sortida es reprodueix amb les pistes previstes i l’informe correspon al lot.
2. Verificar l’arrencada sense sessió i amb volums retardats en un reinici autoritzat. `enabled` i `Linger=yes` no demostren que les carpetes siguin accessibles. No interrompre lots ni reiniciar equips per obtenir evidència sense permís.
3. Reproduir les incidències amb mostres descartables. No obrir funcionalitats noves ni modificar l’alfa, desplegar, publicar artefactes o substituir originals reals sense autorització. La substitució de D016 s’ha provat amb mostres sintètiques; continua restringida al laboratori.

## Límits i qüestions obertes

Conservar el perfil JSON original, identificar aproximacions i no degradar la conversió en silenci. Prioritzar color HDR, sincronització, mescles multicanal, discs i recuperació després d’un tall de xarxa. Abans d’ampliar el programa de proves, revisar permisos de l’API i llicències de les dependències que canviïn. La migració dels informes Python queda separada.

Lidarr com a servei, Jellyfin, Seerr i Bazarr són propostes, no integracions disponibles. La categoria musical `lidarr` no implica una connexió amb l’API.

## Motors en estudi, sense calendari

Noms provisionals per reprendre el debat, no funcionalitats compromeses ni una obligació de crear quatre mòduls. Quan hi hagi un cas d’ús real, revisar el nom, el límit entre motors i com preservar els originals.

| Nom provisional | Feina que podria resoldre |
| --- | --- |
| **Purifier** | Detectar i proposar la retirada de línies publicitàries dels subtítols sense confondre-les amb diàleg. |
| **Synchronizer** | Alinear subtítols amb l’àudio i lletres amb la música. |
| **Scribe** | Uniformitzar metadades internes i fitxers associats de la mateixa carpeta: NFO, SRT i lletres. |
| **Assayer** | Inspeccionar fonts i resultats, contrastar-los amb el perfil i informar de desviacions de qualitat. |

Això no canvia el tractament actual dels subtítols: aprofitar-ne les marques temporals per trobar diàleg no implica importar-los al resultat.
