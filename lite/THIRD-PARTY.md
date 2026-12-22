# Компоненты

Исходный проект AIO-Temp и его иконка — Groyz-soft, MIT, см. LICENSE.
Эта модификация под Intel распространяется с исходниками. Сборка неофициальная.

В программу встроен неизменённый модуль IntelMSR.bin из
[PawnIO.Modules 0.2.12](https://github.com/namazso/PawnIO.Modules/releases/tag/0.2.12).
Copyright (C) 2025 namazso <admin@namazso.eu>. Лицензия LGPL-2.1-or-later.
Заголовки include распространяются с собственными уведомлениями в файлах.
В third-party/PawnIO.Modules лежат сам модуль, текст лицензии COPYING,
исходник IntelMSR.p с заголовками и инструкция сборки в .github/workflows/ci.yml
из [соответствующей версии](https://github.com/namazso/PawnIO.Modules/tree/0.2.12).
Чтобы заменить модуль и пересобрать программу, замените IntelMSR.bin и запустите
build.ps1. Официальный драйвер требует подпись модуля.

SHA-256 release_0_2_12.zip
    09698897ce19b92f1043a2e322cfcf0b1fe823e0b576971b178a65244fb0af9d

SHA-256 IntelMSR.bin
    30a5a302283de1e080dfee99e686eca91d7e53e911095cb91a320fb961f1ce12

## PawnIO 2.2.0

Включён неизменённый официальный [PawnIO_setup.exe](https://github.com/namazso/PawnIO.Setup/releases/tag/2.2.0).
Copyright © 2026 namazso <admin@namazso.eu>. All rights reserved.
This installer can be redistributed unmodified.
PawnIO is provided "as is" without warranty of any kind, either express or implied. Use at your own risk. The authors are not liable for any damages arising from the use of this software.

SHA-256 PawnIO_setup.exe
    1f519a22e47187f70a1379a48ca604981c4fcf694f4e65b734aaa74a9fba3032

Используется публичный интерфейс устройства PawnIO (pawnio_um.h).
Официальный сайт https://pawnio.eu/. Драйвер устанавливается в штатном режиме.
.NET Framework и библиотеки Windows предоставляются системой.
Установщик Lite собран с помощью NSIS 3.11 (https://nsis.sourceforge.io/).
