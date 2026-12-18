%{!?pkgver: %global pkgver 0.1.0~beta1}
%{!?pkgrel: %global pkgrel 3}

%global debug_package %{nil}
%define __strip /bin/true
%global __provides_exclude_from ^/usr/lib/4xlabs-alchemy/.*\.so.*$
%global __requires_exclude ^libbluray\.so\..*$

Name:           4xlabs-alchemy
Version:        %{pkgver}
Release:        %{pkgrel}
Summary:        4Xlabs Alchemy · processament multimèdia, beta tancada 1
License:        MIT
ExclusiveArch:  x86_64

Requires:       /usr/bin/ffmpeg
Requires:       /usr/bin/ffprobe
Requires:       bash
Requires:       python3
Requires:       util-linux
Requires:       systemd

%description
4Xlabs Alchemy coordina la revisió, la conversió i el lliurament de lots
multimèdia utilitzant les eines del sistema.

%install
install -Dm755 "%{_sourcedir}/alchemy-bd" "%{buildroot}/usr/bin/alchemy-bd"
install -Dm755 "%{_sourcedir}/4xlabs-alchemy" "%{buildroot}/usr/bin/4xlabs-alchemy"
install -Dm755 "%{_sourcedir}/pilot.sh" "%{buildroot}/usr/bin/4xlabs-alchemy-service"

install -d -m 755 "%{buildroot}/usr/lib/%{name}"
cp -a "%{_sourcedir}/lib/%{name}/libbluray.so.4"* "%{buildroot}/usr/lib/%{name}/"

install -Dm644 -t "%{buildroot}/usr/share/licenses/%{name}" \
    "%{_sourcedir}/LICENSE" \
    "%{_sourcedir}/THIRD-PARTY.txt" \
    "%{_sourcedir}/CREDITS.md" \
    "%{_sourcedir}/LGPL-2.1-only.txt"

install -Dm644 -t "%{buildroot}/usr/share/%{name}" \
    "%{_sourcedir}/README.md" \
    "%{_sourcedir}/SOURCE_TREE" \
    "%{_sourcedir}/presets.json" \
    "%{_sourcedir}/BETA.md"

cp -R "%{_sourcedir}/public" "%{buildroot}/usr/share/%{name}/"

%files
/usr/bin/4xlabs-alchemy
/usr/bin/alchemy-bd
/usr/bin/4xlabs-alchemy-service
/usr/lib/%{name}
/usr/share/%{name}
%dir /usr/share/licenses/%{name}
%license /usr/share/licenses/%{name}/LICENSE
%license /usr/share/licenses/%{name}/THIRD-PARTY.txt
%license /usr/share/licenses/%{name}/CREDITS.md
%license /usr/share/licenses/%{name}/LGPL-2.1-only.txt
