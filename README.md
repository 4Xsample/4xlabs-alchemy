# 4Xlabs Alchemy — Media Processing Suite

Per preparar pel·lícules, sèries i música per a la biblioteca sense alterar les descàrregues compartides, Alchemy separa els originals del treball temporal i publica la còpia processada al destí escollit.

![Interfície de referència de Transmutator, anterior al canvi de marca del pilot](docs/screenshots/01-web-home.png)

**Powered by Transmutator.** Revisa edicions i pistes abans de començar, tria límits de vídeo i àudio i consulta el resultat de cada fitxer. El pilot s’ha provat amb lots mixtos, Chromium i serveis aïllats. Falta validar l’ús continuat i la reproducció al dispositiu final.

## Estat del projecte

- **Beta tancada 1** · `0.1.0-beta.1`. [Guia del paquet Arch x86-64](alchemy/BETA.md). Paquet signat a GitLab Releases. [Crèdits i llicències](alchemy/CREDITS.md). La [guia del pilot](docs/guides/alchemy-pilot.md) descriu l’arrencada automàtica i les proves.
- **Pilot:** Rust, web React, FFmpeg i FFprobe del sistema, perfils JSON HandBrake. Integracions opcionals amb Radarr, Sonarr i qBittorrent. La LAN del pilot ha de ser de confiança: HTTP sense autenticació. No publicar a internet.
- **Referència:** Transmutator `0.9.2` en Python a `main`, amb TUI pròpia. Punt històric `transmutator-final-alpha`. Les guies originals de Python no instal·len el pilot.
- **Pas següent:** recollir incidències dels participants i validar reproducció directa i estabilitat en altres entorns. Vegeu [estat i criteris](docs/PROJECT_CONTEXT.md).

## Instal·lació i execució ràpida

Des de l’arrel d’un clon Linux de proves amb Rust i FFmpeg, comprova el motor abans de [preparar el paquet i el servei](alchemy/README.md):

```bash
cargo test --locked --manifest-path alchemy/Cargo.toml
cargo run --locked --manifest-path alchemy/Cargo.toml -- doctor
```

En un pilot ja instal·lat, `systemctl --user start 4xlabs-alchemy.service` obre el servei al port `1313`. No executis la preparació sobre una instal·lació existent. La [guia anterior](docs/guides/install-and-run.md) correspon a l’alfa Python.

## Documentació

1. [Context del projecte](docs/PROJECT_CONTEXT.md) — estat, pendents i proper increment.
2. [Arquitectura](docs/architecture.md) — components, flux de dades i límits de confiança.
3. [Registre de decisions](docs/decision-log.md) — les decisions que expliquen el disseny actual.
4. [Fonts](docs/SOURCES.md) — especificacions i eines externes amb traçabilitat.
5. [Instal·lació i arrencada local](docs/guides/install-and-run.md) — preparació, diagnòstic i arrencada web o TUI.
6. [Processament d’un lot](docs/guides/process-media.md) — preparació, revisió del pla i comprovació del resultat.
7. [API local](docs/reference/api.md) — rutes, entrades, respostes i límits d’ús.
8. [Configuració](docs/reference/configuration.md) — paràmetres, ubicació i integracions opcionals.
9. [Orígens](docs/history/origins.md) — disseny i flux operatiu del pipeline de scripts v1.
10. [Visió inicial](docs/history/v2-vision.md) — requisits originals de la reescriptura en Python.
11. [Notes del tema Pip-Boy](docs/history/pipboy-theme-notes.md) — paleta i referències de la TUI.
12. [Fites](docs/history/milestones.md) — evolució de la TUI a la web.
13. [Notes de la versió 0.8.0](docs/history/release-notes-v0.8.0.md) — informe final, efectes CRT i progrés de conversió.
14. [Pilot Alchemy](docs/guides/alchemy-pilot.md) — servei, volums i validació operativa.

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

## Llicència

Consulta la [llicència](LICENSE) i el [registre de canvis](CHANGELOG.md).
