# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
# Cargo strips the programs, so there is nothing for a package of symbols.
%global debug_package %{nil}

Name:           beonux-passkey
Version:        0.0.1
Release:        1%{?dist}
Summary:        Keep passkeys for websites in the security chip of the computer
License:        MIT OR Apache-2.0
URL:            https://github.com/beonux/beonux-passkey
Source0:        %{url}/releases/download/v%{version}/%{name}-%{version}.tar.gz
ExclusiveArch:  x86_64 aarch64

BuildRequires:  cargo >= 1.85
BuildRequires:  gcc
BuildRequires:  make
BuildRequires:  openssl
BuildRequires:  swtpm
BuildRequires:  systemd-rpm-macros
Requires:       polkit
Requires:       systemd
Requires:       tpm2-tss

%description
The service shows browsers a security key made in software. The TPM 2.0 of the
computer makes the keys and signs, and each use asks the person for the
password of the computer. The passkeys stay on this computer only.

%prep
%setup -q

%build
export CARGO_NET_OFFLINE=true RUSTFLAGS="--remap-path-prefix=$PWD=/usr/src/%{name}"
make build PREFIX=%{_prefix}

%check
export CARGO_NET_OFFLINE=true RUSTFLAGS="--remap-path-prefix=$PWD=/usr/src/%{name}"
cargo test --frozen

%install
export CARGO_NET_OFFLINE=true RUSTFLAGS="--remap-path-prefix=$PWD=/usr/src/%{name}"
make install PREFIX=%{_prefix} DESTDIR=%{buildroot}

%post
%systemd_post beonux-passkey.service

%preun
%systemd_preun beonux-passkey.service

%postun
%systemd_postun_with_restart beonux-passkey.service

%files
%license %{_datadir}/licenses/%{name}
%dir %{_prefix}/lib/beonux
%{_prefix}/lib/beonux/beonux-passkeyd
%{_unitdir}/beonux-passkey.service
%{_prefix}/lib/sysusers.d/beonux-passkey.conf
%{_prefix}/lib/udev/rules.d/70-beonux-passkey.rules
%{_mandir}/man8/beonux-passkeyd.8*
%{_datadir}/polkit-1/actions/org.beonux.passkey.policy

%changelog
* Thu Dec 31 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com> - 0.0.1-1
- First package. It is not released yet.
