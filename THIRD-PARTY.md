# Сторонние компоненты

Проект **AIO-Temp** распространяется по лицензии MIT (см. `LICENSE`). В архив/репозиторий входят чужие компоненты, у каждого своя лицензия.

## 1. HWiNFO SDK — `SDK\`

```
SDK\VC#\SystemInfos\vs2008\bin\x64\Release\SystemInfos.exe
SDK\VC#\SystemInfos\vs2008\bin\x64\Release\SystemInfos.exe.config
SDK\VC#\SystemInfos\vs2008\bin\x64\Release\HWiNFO64.dll
SDK\VC#\SystemInfos\vs2008\bin\x64\Release\Newtonsoft.Json.dll
```

- `SystemInfos.exe`, `HWiNFO64.dll` — © Martin Malík / REALiX s.r.o., часть **HWiNFO SDK** и программы **LOVINGCOOL Display 1.0.13**. Права на эти файлы принадлежат их авторам; здесь они лежат только для совместимости, чтобы программа работала «из коробки».
- Лицензия MIT этого проекта **не распространяется** на эти файлы.
- Если публикуешь проект публично и не хочешь распространять чужие бинарники — удали папку `SDK\` из репозитория/релиза и попроси пользователей скопировать её из своей установки LOVINGCOOL. Программа ищет её по пути `SDK\VC#\SystemInfos\vs2008\bin\x64\Release\`.
- Драйвер HWiNFO (`HWiNFO_x64_*.sys`) не входит в архив: `SystemInfos.exe` извлекает и загружает его сам, из `%TEMP%`.

## 2. Newtonsoft.Json — `Newtonsoft.Json.dll`

- © James Newton-King, лицензия **MIT**: https://github.com/JamesNK/Newtonsoft.Json/blob/master/LICENSE.md
- Используется для разбора JSON от `SystemInfos.exe`.

## 3. .NET Framework 4.8

- Компилятор `csc.exe` и библиотеки `System.*` — © Microsoft, поставляются вместе с Windows. В архив не входят.
