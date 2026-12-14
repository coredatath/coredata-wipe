#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 CoreData LLC
# SPDX-License-Identifier: GPL-3.0-or-later
"""Genera variables UEFI (OVMF) con Secure Boot activo y distintos certificados en db.

Requiere: pip install virt-firmware ; paquete ovmf (OVMF_VARS_4M.fd)
Salida, en la carpeta actual:
  vars_viejo_2011.fd    Windows PCA 2011 + Microsoft UEFI CA 2011 (equipo viejo)
  vars_comun.fd         los cuatro certificados de 2011 y 2023 (equipo común)
  vars_nuevo_2023.fd    solo Microsoft UEFI CA 2023 (equipo nuevo)
  vars_securedcore.fd   solo Windows UEFI CA 2023, sin CA de terceros (Secured-core)
"""
import sys
from virt.firmware.efi import efivar, certs, guids
from virt.firmware import vars as fwvars

BASE = "/usr/share/OVMF/OVMF_VARS_4M.fd"
ORIGINAL = efivar.EfiVarList.add_microsoft_keys


def only_2011(self, ms_db="all"):
    self.add_cert_resource("db", guids.MicrosoftVendor, certs.MS_WIN_2011, False)
    self.add_cert_resource("db", guids.MicrosoftVendor, certs.MS_3RD_2011, False)


def build(out, ms_db, kek, custom=None):
    efivar.EfiVarList.add_microsoft_keys = custom or ORIGINAL
    sys.argv = ["virt-fw-vars", "-i", BASE, "-o", out, "--enroll-microsoft",
                "--microsoft-db", ms_db, "--microsoft-kek", kek, "--sb"]
    try:
        fwvars.main()
    except SystemExit:
        pass
    efivar.EfiVarList.add_microsoft_keys = ORIGINAL


build("vars_viejo_2011.fd", "all", "2011", only_2011)
build("vars_comun.fd", "all", "all")
build("vars_nuevo_2023.fd", "uefi23", "all")
build("vars_securedcore.fd", "win23", "all")

NAMES = ["Microsoft Corporation UEFI CA 2011", "Microsoft UEFI CA 2023",
         "Windows Production PCA 2011", "Windows UEFI CA 2023"]
for f in ["vars_viejo_2011.fd", "vars_comun.fd", "vars_nuevo_2023.fd", "vars_securedcore.fd"]:
    data = open(f, "rb").read()
    print(f, "->", [n for n in NAMES if n.encode() in data])
