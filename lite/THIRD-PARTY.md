# Компоненты и правовая информация

Исходный проект AIO-Temp и его иконка — Groyz-soft, MIT, см. `LICENSE`.
Эта модификация под Intel распространяется с исходниками. Сборка неофициальная и не связана с проектом PawnIO (namazso), его автором или правообладателями.

## PawnIO.Modules 0.2.12 (модуль IntelMSR)

В программу встроен неизменённый модуль `IntelMSR.bin` из
[PawnIO.Modules 0.2.12](https://github.com/namazso/PawnIO.Modules/releases/tag/0.2.12).
Copyright (C) 2025 namazso <admin@namazso.eu>. Лицензия **LGPL-2.1-or-later**.
Текст лицензии — `third-party/PawnIO.Modules/COPYING`.
В `third-party/PawnIO.Modules` лежат сам модуль, текст лицензии COPYING,
исходник `IntelMSR.p` с заголовками и инструкция сборки в `.github/workflows/ci.yml`
из [соответствующей версии](https://github.com/namazso/PawnIO.Modules/tree/0.2.12).
Чтобы заменить модуль и пересобрать программу, замените `IntelMSR.bin` и запустите
`build.ps1`. Официальный драйвер требует подпись модуля.

SHA-256 release_0_2_12.zip
    09698897ce19b92f1043a2e322cfcf0b1fe823e0b576971b178a65244fb0af9d

SHA-256 IntelMSR.bin
    30a5a302283de1e080dfee99e686eca91d7e53e911095cb91a320fb961f1ce12

## PawnIO 2.2.0 (драйвер и официальный установщик)

PawnIO — отдельный проект namazso: https://github.com/namazso/PawnIO (тег `2.2.0`), https://pawnio.eu/.
Для исходников открытой редакции — Copyright (C) 2026 namazso <admin@namazso.eu>. Лицензия **GPL-2.0-or-later** со специальным исключением: программы, которые взаимодействуют с PawnIO исключительно через интерфейс DeviceIoControl, не являются производными работами и могут распространяться под собственными лицензиями (в том числе MIT).

Для открытой редакции полный текст GPL-2.0 — `third-party/PawnIO.Setup/COPYING`; исходный код драйвера доступен по адресу https://github.com/namazso/PawnIO/tree/2.2.0.

В установочный комплект Lite входит неизменённый официальный `PawnIO_setup.exe` из
[релиза 2.2.0](https://github.com/namazso/PawnIO.Setup/releases/tag/2.2.0).
Официальная бинарная редакция проприетарная. Автор разрешает распространение неизменённого установщика. [Разъяснение автора](https://github.com/namazso/PawnIO.Modules/wiki/Using-PawnIO-Modules#licensing-considerations). Автор AIO-Temp Lite не является автором PawnIO.

SHA-256 PawnIO_setup.exe
    1f519a22e47187f70a1379a48ca604981c4fcf694f4e65b734aaa74a9fba3032

Используется публичный интерфейс устройства PawnIO (`DeviceIoControl`). Приложение AIO-Temp Lite не содержит кода PawnIO и не изменяет его.
Официальный сайт: https://pawnio.eu/. Драйвер устанавливается в штатном режиме.

## Прочее

.NET Framework и библиотеки Windows предоставляются системой и в комплект не входят.
Установщик Lite собран с помощью NSIS (https://nsis.sourceforge.io/). NSIS не входит в комплект и распространяется под собственной лицензией.
