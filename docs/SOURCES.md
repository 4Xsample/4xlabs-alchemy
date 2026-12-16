# Fonts i referències externes

## Operació sense sessió · 2026-12-15

- `loginctl(1)`, systemd 262: `enable-linger` i `show-user` per a la persistència del gestor d’usuari abans de l’inici de sessió i després de sortir-ne.
- `systemctl(1)`, systemd 262: `--user`, `enable`, `disable`, `is-enabled` i `is-active`. L’habilitació no és l’estat d’execució.
- `findmnt(8)` d’util-linux i `/proc/self/mountinfo`: contrast dels punts de muntatge declarats a `fstab` amb els presents abans d’obrir la web.

## Adaptadors experimentals · 2026-12-14

- [Radarr API](https://radarr.video/docs/api/) i [Sonarr API](https://sonarr.tv/docs/api/): cua i parseig amb metadades explícites. El candidat només cobreix la família v3, no pressuposa compatibilitat amb Sonarr v5.
- [qBittorrent Web API](https://github.com/qbittorrent/qBittorrent/wiki/WebUI-API-(qBittorrent-5.0)): sessió, llistat i canvi de categoria amb comprovació posterior.

## Fonts comprovades el 2026-12-14

- libbluray 1.5.1, capçalera pública `libbluray/bluray.h`: ABI de títols, clips, capítols i pistes; `bd_get_titles`, `bd_get_title_info`, `bd_select_playlist` i `bd_seek_time`.
- FFmpeg 9.1, `ffmpeg -h protocol=bluray` i `ffprobe`: selecció de playlist, còpia de fluxos, discontinuïtats i verificació de l’MKV.

- [PyInstaller](https://pyinstaller.org/en/stable/): distribució amb intèrpret inclòs i builds per sistema operatiu.
- [Distribució amb Tauri](https://v2.tauri.app/distribute/) i [binaris auxiliars](https://v2.tauri.app/develop/sidecar/): formats d’instal·lació i necessitat de preparar els binaris per plataforma i arquitectura. Alternatives en estudi, no dependències adoptades.

- HandBrake: [presets personalitzats](https://handbrake.fr/docs/en/latest/advanced/custom-presets.html), [CLI](https://handbrake.fr/docs/en/latest/cli/command-line-reference.html) i [gestió de versions](https://github.com/HandBrake/HandBrake/blob/master/libhb/preset.c). Importació i exportació JSON, comportament de selecció de pistes i compatibilitat de versions.

## Referències anteriors

Enllaços i especificacions consultats el **2026-12-01**. La consulta és documental; no valida cap instància de viu.

- [Radarr — especificació OpenAPI v3](https://raw.githubusercontent.com/Radarr/Radarr/develop/src/Radarr.Api.V3/openapi.json) i [Sonarr — especificació OpenAPI v3](https://raw.githubusercontent.com/Sonarr/Sonarr/develop/src/Sonarr.Api.V3/openapi.json): rutes de *status*, cua, interpretació de noms de llançament i catàleg per a la resolució de metadades. Les especificacions enllacen a les branques de desenvolupament; el contracte d’una instància concreta pot variar.
- [qBittorrent — WebUI API 5.0](https://github.com/qbittorrent/qBittorrent/wiki/WebUI-API-(qBittorrent-5.0)) i [qbittorrent-api](https://github.com/rmartin16/qbittorrent-api): autenticació del client WebUI i operacions sobre categories de torrents.
- [HandBrake CLI](https://handbrake.fr/docs/en/latest/cli/cli-guide.html): presets, selecció de pistes d’àudio i opcions de conversió de vídeo.
- [FFmpeg](https://ffmpeg.org/ffmpeg.html) i [FFprobe](https://ffmpeg.org/ffprobe.html): conversió d’àudio i inspecció de fluxos, etiquetes i durada del contenidor.
- [rsync — manual](https://download.samba.org/pub/rsync/rsync.1): transferència local o a volums muntats i retirada de fitxers d’origen de la transferència.
- [FastAPI](https://github.com/fastapi/fastapi), [Vite](https://vite.dev/guide/) i [Textual](https://textual.textualize.io/): API i servei web, build del client i interfície de terminal, respectivament.
- [Python 3.14 — venv](https://docs.python.org/3.14/library/venv.html) i [npm ci](https://docs.npmjs.com/cli/commands/npm-ci/): aïllament de l’entorn i instal·lació a partir del lockfile del client.
- [Fallout4TerminalTheme](https://github.com/B4T3S/Fallout4TerminalTheme): inspiració visual original; vegeu les [notes del tema](history/pipboy-theme-notes.md).
- [XDG Base Directory Specification](https://specifications.freedesktop.org/basedir/latest/): ubicació de la configuració d’usuari; la migració dels informes queda pendent.

## Distribució i substitució de fitxers · verificació 2026-12-14

- [FFmpeg: llicències](https://ffmpeg.org/legal.html): opcions LGPL/GPL i consideracions de redistribució i patents (D014).
- [systemd.exec](https://www.freedesktop.org/software/systemd/man/latest/systemd.exec.html): `LoadCredentialEncrypted=` i credencials d’unitat (D015).
- [rename(2)](https://man7.org/linux/man-pages/man2/rename.2.html): substitució atòmica a la mateixa ruta i restricció de sistema de fitxers (D016).

## Verificació de la revisió Arch 2 · 2026-12-16

- `gpg(1)` i [interfície de GnuPG](https://www.gnupg.org/documentation/manuals/gnupg/): signatura separada, clauer temporal i comprovació de la subclau i de la clau principal amb `VALIDSIG`.
- [Manual de pacman](https://man.archlinux.org/man/pacman.8.en): instal·lació local amb `-U`, consulta amb `-Q` i retirada amb `-R`. El clauer del gestor de paquets és independent del personal.
- GitLab Releases, projecte `rossell_j/4xlabs-alchemy`, etiqueta `v0.1.0-beta.1-arch.3`: versió, fitxers de distribució i revisió del codi font.
