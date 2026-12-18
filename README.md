# 4Xlabs Alchemy — Media Processing Suite

Alchemy prepara pel·lícules, sèries i música per a una biblioteca multimèdia sense haver de convertir i traslladar cada fitxer a mà. Pots treballar directament amb discos locals o preparar còpies de treball per continuar convertint si falla la xarxa.

![Inici d’Alchemy amb les tres fases de Sèries activades i les altres categories desmarcades](docs/screenshots/02-alchemy-home.png)

**Powered by Transmutator.** La beta permet revisar pistes i edicions, convertir per lots i comprovar el lliurament. S’han provat els paquets en contenidors nets d’Arch Linux, Ubuntu 26.04, Fedora 43–45 i Alpine 3.25, i el client amb Chromium; resta pendent validar-los en màquines reals de Kubuntu, Nobara, Bazzite i NAS. No s’ha acreditat l’equivalència completa amb HandBrake ni la reproducció directa en tots els dispositius.

## Estat del projecte

- **Maduresa:** projecte mantingut. Beta tancada amb descàrrega pública per a proves supervisades.
- **Versió interna:** `0.1.0-beta.1` · etiquetes `v0.1.0-beta.1-arch.3` / `v0.1.0-beta.1-multi.1` · paquets Arch/CachyOS (`.pkg.tar.zst`), Kubuntu 26.04 (`.deb`), Nobara 43–44 / Bazzite 44–45 (`.rpm`) i imatge Docker (`reg.git.4xsample.cat/rossell_j/4xlabs-alchemy:0.1.0-beta.1`).
- **Funciona:** mode directe, tres cues amb còpies locals, verificació, informes i integracions opcionals amb Radarr, Sonarr i qBittorrent.
- **En curs:** estabilitat en altres equips, validació audiovisual i recuperació. Un lot interromput no es reprèn sol.

La branca predeterminada de GitLab i de treball és `develop/alchemy`. `main` conserva l’alfa Python de Transmutator (`transmutator-final-alpha`); no és la branca de la beta.

## Instal·lació i execució ràpida

En un compte nou d’Arch Linux / CachyOS x86-64 amb systemd d’usuari, descarrega el paquet de **GitLab → Releases** i [verifica el paquet i la signatura](alchemy/BETA.md#verificació-del-paquet-signat). No continuïs si la verificació falla. El servei escolta a totes les interfícies al port `1313`, sense autenticació ni TLS. Utilitza només una xarxa de confiança.

Des de la carpeta de descàrrega, amb el port lliure i sense cap pilot preexistent:

```bash
sudo pacman -U ./4xlabs-alchemy-0.1.0.beta1-3-x86_64.pkg.tar.zst &&
4xlabs-alchemy doctor &&
4xlabs-alchemy-service init "$HOME/Alchemy-Beta" &&
systemctl --user daemon-reload &&
systemctl --user start 4xlabs-alchemy.service &&
systemctl --user is-active 4xlabs-alchemy.service
```

Si retorna `active`, obre `http://127.0.0.1:1313` i [prova un fitxer descartable](docs/guides/alchemy-first-run.md). `init` només es fa una vegada. Per actualitzar una instal·lació existent, consulta la [guia del paquet](alchemy/BETA.md#actualitzar-tornar-enrere-o-retirar).

### Altres distribucions i Docker

- **Kubuntu 26.04 LTS:** paquet `.deb` signat a **GitLab → Releases** (`sudo apt install ./4xlabs-alchemy_0.1.0~beta1-3+ubuntu26.04_amd64.deb`).
- **Nobara 43 / 44 i Bazzite 44 / 45:** paquet `.rpm` signat a **GitLab → Releases** (`sudo dnf install` a Nobara; `rpm-ostree install` i reinici a Bazzite).
- **Docker (Alpine 3.25):** imatge publicada a `reg.git.4xsample.cat/rossell_j/4xlabs-alchemy:0.1.0-beta.1` (execució sense privilegis `--user UID:GID`, volums `/config` i `/data`, plantilla a [alchemy/docker-compose.example.yml](alchemy/docker-compose.example.yml)).

Consulta tots els passos complets de verificació i instal·lació a la [guia de la beta](alchemy/BETA.md).

## Documentació

1. [Context del projecte](docs/PROJECT_CONTEXT.md) — estat, pendents i proper increment.
2. [Arquitectura](docs/architecture.md) — components, flux de dades i límits de confiança.
3. [Registre de decisions](docs/decision-log.md) — les decisions que expliquen el disseny actual.
4. [Fonts](docs/SOURCES.md) — especificacions i eines externes amb traçabilitat.
5. [Instal·lació de l’alfa Python](docs/guides/install-and-run.md) — preparació, diagnòstic i arrencada web o TUI.
6. [Lot amb l’alfa Python](docs/guides/process-media.md) — preparació, revisió del pla i comprovació del resultat.
7. [API local](docs/reference/api.md) — rutes, entrades, respostes i límits d’ús.
8. [Configuració](docs/reference/configuration.md) — paràmetres, ubicació i integracions opcionals.
9. [Orígens](docs/history/origins.md) — disseny i flux operatiu del pipeline de scripts v1.
10. [Visió inicial](docs/history/v2-vision.md) — requisits originals de la reescriptura en Python.
11. [Notes del tema Pip-Boy](docs/history/pipboy-theme-notes.md) — paleta i referències de la TUI.
12. [Fites](docs/history/milestones.md) — evolució de la TUI a la web.
13. [Notes de la versió 0.8.0](docs/history/release-notes-v0.8.0.md) — informe final, efectes CRT i progrés de conversió.
14. [Pilot Alchemy](docs/guides/alchemy-pilot.md) — servei, volums i validació operativa.
15. [Primera prova de la beta](docs/guides/alchemy-first-run.md) — paquet signat, prova directa i comprovació del resultat.
16. [Validació de les fases A–E](docs/history/validation-plan.md) — què es va mesurar i què no demostra el banc de proves.

## Estructura del repositori

```text
.
├── alchemy/              # Pilot Rust, llançador i proves del paquet
├── bench/                # Comparatives i criteris de validació
├── docs/                 # Context, arquitectura, guies, referència i historial
├── Pipboy-Transfer/       # Client web i eines de build
├── src/                  # Pipeline, API i TUI en Python
└── tests/                # Proves automatitzades
```

## Llicència i crèdits

Codi propi sota [llicència MIT](LICENSE). Consulta els [crèdits i les llicències de tercers](alchemy/CREDITS.md) i el [registre de canvis](CHANGELOG.md).
