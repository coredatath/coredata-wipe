<p align="center">
  <img src="docs/logo.png" alt="Logo de CoreData Wipe" width="160">
</p>

<h1 align="center">CoreData Wipe</h1>

<p align="center">
  <strong>Borrado seguro, remoto y desatendido de equipos Windows</strong><br>
  nwipe y ShredOS · Secure Boot sigue activo · sin memoria USB de arranque · certificados y hoja de vida en PDF por cada equipo
</p>

<p align="center">
  <a href="https://github.com/coredatath/coredata-wipe/actions/workflows/build.yml"><img alt="Compilación" src="https://github.com/coredatath/coredata-wipe/actions/workflows/build.yml/badge.svg"></a>
  <a href="https://github.com/coredatath/coredata-wipe/releases/latest"><img alt="Última versión" src="https://img.shields.io/github/v/release/coredatath/coredata-wipe?label=versi%C3%B3n"></a>
  <a href="LICENSE"><img alt="Licencia: GPL-3.0-or-later" src="https://img.shields.io/badge/licencia-GPL--3.0--or--later-blue"></a>
  <img alt="Plataforma: Windows 10 y 11" src="https://img.shields.io/badge/plataforma-Windows%2010%20%7C%2011-0078D6">
</p>

<p align="center">
  <a href="#capturas-de-pantalla">Capturas</a> ·
  <a href="../../releases/latest">Descargar</a> ·
  <a href="docs/HISTORY.md">Historia del proyecto</a> ·
  <a href="CHANGELOG.md">Cambios</a> ·
  <a href="README.md">Read in English</a>
</p>

> [!CAUTION]
> CoreData Wipe **destruye de forma permanente todos los datos de todos los discos internos** del equipo donde se ejecuta. Para eso existe. Lea las [salvaguardas](#salvaguardas) antes de usarlo y pruébelo primero en una máquina virtual.

CoreData Wipe se ejecuta en el equipo Windows que se va a borrar: en persona, por soporte remoto o en silencio desde una herramienta RMM como Datto RMM. Funciona en cinco pasos:

1. Revisa el equipo.
2. Genera la hoja de vida del equipo en PDF.
3. Copia un entorno de arranque firmado a una partición nueva de 512 MB.
4. Programa un único arranque hacia ese entorno.
5. Al reiniciar, [ShredOS](https://github.com/PartialVolume/shredos.x86_64) y nwipe borran todos los discos internos sin nadie frente al equipo, y dejan los certificados de borrado en una memoria USB.

Lo creó [CoreData](https://coredata.pro) para retirar portátiles de alquiler en las sedes de sus clientes sin enviar un técnico.

## Cómo funciona

```
Windows (CoreData Wipe)                      Siguiente arranque (una sola vez)
─────────────────────────                    ───────────────────────────────────────────
1. Revisión: llaves de Secure Boot,          Firmware UEFI
   BitLocker, RAM, espacio, serial             └─ shimx64.efi   firmado por Microsoft (UEFI CA 2011 y 2023)
2. Hoja de vida (PDF)                             └─ grubx64.efi   firmado por Debian
3. Reduce C: en 528 MB y crea una                   └─ Linux 6.12  firmado por Debian (modo lockdown)
   partición FAT32 oculta "CDWIPE"                       └─ espacio de usuario de ShredOS 0.43.1
4. Copia los archivos de arranque a ella                     ├─ verificación del serial: apaga si no coincide
   y a la partición de sistema EFI                           ├─ nwipe: método, rondas y verificación de la plantilla
5. bcdedit: entrada de arranque de un uso                    └─ certificados y hoja de vida → memoria USB
6. Suspende BitLocker por un reinicio
```

La cadena de arranque usa el shim, el GRUB y el kernel firmados de Debian. Por eso funciona en los equipos que confían en la CA de terceros de Microsoft, que son la gran mayoría, sin apagar Secure Boot.

## Funciones

- **Interfaz nativa de Windows** (Rust y [Slint](https://slint.dev)). Es un asistente de seis pasos: inicio, plantilla, revisión del equipo, orden de trabajo, confirmación y preparación.
- **Línea de comandos silenciosa** para herramientas RMM, con salida JSON y códigos de salida documentados.
- **Plantillas por cliente** (`.cdwipe`):
  - organización, cliente, técnico y logo para los certificados;
  - método de borrado, rondas y verificación;
  - exportación e importación entre equipos, con firma HMAC opcional.
- **Hoja de vida en PDF**: hardware, discos, salud de la batería, estado de Secure Boot y BitLocker, y el borrado programado. Se guarda en el equipo y también llega a la memoria USB junto con los certificados.
- **Revisión de Secure Boot antes de cualquier cambio.** La aplicación lee la base `db` del firmware y predice si la cadena firmada arrancará. No continúa en equipos que no la arrancarían, como los equipos Secured-core.
- **Reversible hasta el reinicio.** «Deshacer» quita la entrada de arranque y la partición, y devuelve el espacio a C:.

## Capturas de pantalla

Las capturas están en inglés y se tomaron en modo demostración (`CDWIPE_DEMO=1`), que recorre todo el asistente con un inventario de ejemplo y escribe los archivos de arranque en una carpeta en lugar del disco. El cliente y el equipo son ficticios. En un Windows en español la aplicación se ve en español.

| | |
|---|---|
| ![Inicio](docs/screenshots/01-start.png) | ![Plantillas](docs/screenshots/02-templates.png) |
| **Inicio.** Lo que hará la aplicación y el estado del sistema de borrado incluido. | **Plantilla.** La configuración predeterminada y las plantillas de los clientes. |
| ![Editor de plantillas](docs/screenshots/03-template-editor.png) | ![Revisión en curso](docs/screenshots/04-computer-check-running.png) |
| **Editor de plantillas.** Prestador, cliente, método de borrado, opciones del certificado y logo. | **Revisión en curso.** Cada parte con su duración y un estimado según las revisiones anteriores en el mismo equipo. Se puede cancelar. |
| ![Resultado de la revisión](docs/screenshots/05-computer-check.png) | ![Orden de trabajo](docs/screenshots/06-work-order.png) |
| **Resultado de la revisión.** Bloqueos y avisos, hardware, Secure Boot, BitLocker y los discos que se borrarán. | **Orden de trabajo.** Número de orden, activo, serial y observaciones, y la hoja de vida. |
| ![Confirmación](docs/screenshots/07-confirm.png) | ![Preparación](docs/screenshots/08-preparation.png) |
| **Confirmación.** El técnico escribe el serial y acepta que el borrado es irreversible. | **Preparación.** Cada paso a medida que avanza. Hasta el reinicio todo se puede deshacer. |
| ![Acerca de e idioma](docs/screenshots/09-about-language.png) | ![Hoja de vida](docs/screenshots/10-pre-erasure-report.png) |
| **Acerca de.** Licencia, componentes de terceros y el selector de idioma. | **Hoja de vida** (primera página del PDF). |

## Salvaguardas

- La identidad del equipo se comprueba dos veces: al preparar el trabajo y otra vez dentro de ShredOS antes de borrar. Se usa el primer identificador útil entre el serial SMBIOS del sistema, el UUID del sistema y el serial de la placa base; los valores genéricos ("To be filled by O.E.M.", vacíos o solo ceros) se descartan. Si no coincide, el equipo se apaga sin borrar y el siguiente arranque vuelve a Windows. Si ningún identificador sirve, el técnico puede omitir la verificación de forma explícita, y queda registrado en la hoja de vida.
- El técnico debe escribir el serial y marcar una confirmación explícita.
- Antes de escribir nada se revisan la compatibilidad con Secure Boot, el estado de BitLocker, la RAM (mínimo 2 GB) y el espacio libre.
- La entrada de arranque es de un solo uso (`bootsequence`). Si el entorno de borrado no arranca, el siguiente reinicio vuelve a Windows.
- Las memorias USB nunca se borran (`--nousb`).
- Al preparar el trabajo debe haber conectada una memoria USB en FAT32 o exFAT, porque los certificados se guardan en ella y sin ella se pierden. El técnico puede omitir esta revisión de forma explícita (por ejemplo, para conectarla después), y queda registrado en la hoja de vida.

## Requisitos

| | |
|---|---|
| Windows | Windows 10 u 11 de 64 bits, en modo UEFI, con disco de sistema GPT |
| Secure Boot | Apagado, o activo con la Microsoft UEFI CA 2011 o 2023 en `db` |
| Memoria | 2 GB o más (el entorno de borrado corre completo en RAM) |
| Disco | Unos 514 MB sin asignar en el disco del sistema, o que C: pueda reducirse unos 600 MB |
| Certificados | Una memoria USB en FAT32 o exFAT conectada durante el borrado |

No se admiten: modo BIOS heredado, equipos Secured-core que no confían en la CA de terceros, Windows en ARM.

## Estado del proyecto

La versión 0.6 es una **versión de prueba**. Todavía no se ha usado en equipos de clientes.

| Área | Estado |
|---|---|
| Cadena de arranque con Secure Boot (`db` solo 2011, solo 2023 y mixta) | Probada en QEMU/OVMF |
| Borrado completo, certificados y hoja de vida en la USB | Probados en QEMU/OVMF |
| Rechazo de firmware Secured-core | Probado en QEMU/OVMF |
| Revisión del equipo en Windows | Ejecutada en Windows en una máquina virtual de Proxmox y en el Windows de cada compilación de CI |
| Pasos de preparación en Windows (partición, archivos EFI, entrada de arranque de un uso, deshacer) | Ejecutados en el Windows de cada compilación de CI, sin reiniciar |
| Reinicio y borrado lanzados desde un Windows real, suspensión de BitLocker | **Aún sin confirmar** |
| Firmware de Dell, HP y Lenovo | Aún sin probar |
| Firma de código | Pendiente |

El plan de pruebas está en [docs/TESTING.md](docs/TESTING.md), y la historia del proyecto, con cada decisión y cada resultado de prueba, en [docs/HISTORY.md](docs/HISTORY.md) (en inglés).

## Instalación

Descargue `CoreDataWipe-<versión>-setup.exe` desde la [última publicación](../../releases/latest) y verifíquelo con `SHA256SUMS`. Todas las versiones, con sus notas y su código fuente, están en [Releases](../../releases); los cambios se resumen en [CHANGELOG.md](CHANGELOG.md). El instalador acepta `/S` para instalar en silencio.

## Actualizaciones

Al abrirse, CoreData Wipe consulta en GitHub si hay una versión más nueva. Si la hay, ofrece descargarla, comprobar su suma SHA-256 con el `SHA256SUMS` de la publicación y ejecutar el instalador. No envía ningún dato del equipo; solo pide la información pública de la publicación. Para desactivar la consulta, por ejemplo en redes sin internet, defina la variable de entorno `CDWIPE_SIN_ACTUALIZACIONES=1`.

## Uso

### Interfaz gráfica

Abra **CoreData Wipe** desde el menú Inicio (pide permisos de administrador) y siga los pasos. Las plantillas se guardan en `%ProgramData%\CoreDataWipe\plantillas`. Las hojas de vida y el registro de actividad quedan en `%ProgramData%\CoreDataWipe\informes` y `registro.log`.

### Línea de comandos (RMM)

```powershell
$cli = "C:\Program Files\CoreData Wipe\coredata-wipe.exe"

& $cli --json diagnostico --serial PF1ABC23            # solo revisa, no cambia nada
& $cli --json preparar --plantilla cliente.cdwipe `
       --orden OT-2026-0001 --serial PF1ABC23 --si --reiniciar 60
& $cli --json deshacer --si                            # cancela antes del reinicio
```

| Código de salida | Significado |
|---|---|
| 0 | Correcto |
| 2 | Bloqueado por la revisión del equipo |
| 3 | Plantilla, trabajo o paquete de arranque inválido |
| 4 | Error del sistema |
| 5 | Cancelado |

### Idioma

La interfaz, los mensajes y la hoja de vida en PDF están en español y en inglés. La aplicación sigue el idioma de pantalla de Windows (español si Windows está en español, inglés en los demás casos); «Acerca de y licencias» tiene un selector, y `CDWIPE_IDIOMA=es` o `CDWIPE_IDIOMA=en` manda sobre ambos. Las opciones de la línea de comandos y los nombres de los campos JSON están en español en ambos casos, para que los scripts funcionen igual en todas partes.

## Compilar desde el código

Vea [docs/BUILDING.md](docs/BUILDING.md).

## Licencia

CoreData Wipe es software libre, publicado bajo la [Licencia Pública General de GNU v3.0 o posterior](LICENSE).

El instalador también distribuye software de terceros con sus propias licencias, entre ellos ShredOS y nwipe (GPL-2.0), GRUB (GPL-3.0), Linux (GPL-2.0), shim (BSD) y Slint (GPL-3.0). La lista completa, las versiones exactas y dónde obtener su código fuente están en [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

CoreData Wipe no está afiliado a los proyectos ShredOS, nwipe, Debian ni Microsoft, ni cuenta con su respaldo. Las marcas pertenecen a sus dueños.

## Aviso

Este software se entrega «tal cual», sin garantía de ningún tipo (secciones 15 y 16 de la licencia). Usted es responsable de tener autorización para borrar un equipo y de comprobar que es el correcto. El método de nwipe es la sobrescritura. Si basta para una norma o regulación concreta (NIST SP 800-88 u otras) depende del medio y de su propia política.

## Contribuciones y seguridad

- Las contribuciones son bienvenidas; vea [CONTRIBUTING.md](CONTRIBUTING.md).
- Respete el [código de conducta](CODE_OF_CONDUCT.md).
- Reporte las vulnerabilidades en privado, como indica [SECURITY.md](SECURITY.md), nunca en un issue público.

## Agradecimientos

CoreData Wipe existe gracias a:

- los proyectos [nwipe](https://github.com/martijnvanbrummelen/nwipe) y [ShredOS](https://github.com/PartialVolume/shredos.x86_64), que hacen el borrado;
- el equipo de Secure Boot de Debian, cuyo shim, GRUB y kernel firmados hacen posible la cadena de arranque;
- [Slint](https://slint.dev), por la interfaz gráfica.
