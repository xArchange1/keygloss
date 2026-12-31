<p align="center">
  <img src="../../src-tauri/icons/128x128@2x.png" width="96" alt="Keygloss">
</p>

<h1 align="center">Keygloss</h1>

<p align="center">Приватная современная альтернатива Punto Switcher</p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <b>Русский</b>
</p>

<p align="center">
  <a href="https://github.com/xArchange1/keygloss/releases"><img src="https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2FxArchange1%2Fkeygloss%2Fbadges%2Fdownloads.json&label=%D1%81%D0%BA%D0%B0%D1%87%D0%B8%D0%B2%D0%B0%D0%BD%D0%B8%D1%8F" alt="Скачивания"></a>
</p>

<p align="center">
  <a href="https://keygloss.com/ru/"><img src="../media/banner-ru.webp" alt="Баннер Keygloss: Больше никаких Ghbdtn. Keygloss сам исправит текст и переключит раскладку, пока вы печатаете."></a>
</p>

<p align="center"><a href="https://youtu.be/hCwC3H6UGZY"><img src="../media/video.webp" width="320" alt="Смотреть демо Keygloss на YouTube"></a><br><a href="https://youtu.be/hCwC3H6UGZY">▶ Смотреть демо на YouTube</a></p>

---

Набираете `ghbdtn`, получаете `привет`, и раскладка переключается сама. RU ↔ EN, на лету или по сочетанию клавиш.

## Возможности

- Лёгкий: около 25 МБ памяти в фоне на Windows.
- Исправление опечаток, сниппеты и исключения для программ.
- История последних автоматических исправлений, хранится только на этом компьютере.
- Обновления с GitHub, стабильные или бета.
- Поддерживаемые языки: английский и русский.

## Скриншоты

<table>
  <tr>
    <td width="50%"><img src="../media/layout-switching-ru.webp" alt="Настройки переключения раскладки в светлой теме"></td>
    <td width="50%"><img src="../media/snippets-ru.webp" alt="Страница сниппетов в тёмной теме"></td>
  </tr>
  <tr>
    <td align="center"><sub>Переключение раскладки: автоисправление, срабатывание и правка текста</sub></td>
    <td align="center"><sub>Сниппеты: сокращения, которые разворачиваются в текст</sub></td>
  </tr>
</table>

## Установка

| Система | Команда |
| --- | --- |
| Windows | `winget install xArchange1.keygloss` |
| macOS | `brew install --cask xArchange1/tap/keygloss`<br><br>[Поддержите проект](#поддержать-проект), чтобы помочь с покупкой Apple Developer ID. |
| Linux | <code>curl -fsSL https://raw.githubusercontent.com/xArchange1/keygloss/main/packaging/linux/install.sh | sh</code> |

Версия для Linux пока в стадии бета-тестирования. macOS пока не поддерживается: сборка по-прежнему входит в релизы, но почти не тестируется. Команда winget пока не работает: скачайте установщик из [Releases](https://github.com/xArchange1/keygloss/releases/latest).

### Linux

Скрипт устанавливает `.deb` (Debian, Ubuntu) или `.rpm` (Fedora, openSUSE) из последнего выпуска, для x86_64. Чтобы обновиться, запустите его снова: Keygloss сообщает о новых версиях, но сам их не устанавливает. Пакет можно установить и вручную из [Releases](https://github.com/xArchange1/keygloss/releases).

- Нужна KDE Plasma 6 на Wayland: через неё Keygloss читает и переключает раскладки. Другие среды и сеансы X11 пока не поддерживаются.
- Keygloss читает клавиатуры напрямую (`/dev/input`) и печатает через виртуальную клавиатуру (`uinput`). Пакет добавляет правило udev, которое даёт к ним доступ пользователю, вошедшему в систему. Читать ввод с клавиатуры после этого может и любая запущенная вами программа.
- Выделенный текст читается через Ctrl+C, поля паролей не распознаются. Текст, который не набрать ни в одной из установленных раскладок, вставляется через Ctrl+V, а терминалы это сочетание не принимают.

## Разработка

Нужны Rust (MSVC на Windows, Xcode Command Line Tools на macOS), Node и pnpm. На Linux — ещё [зависимости Tauri](https://tauri.app/start/prerequisites/#linux) и `libxkbcommon-dev`.

```
pnpm install
pnpm tauri dev
```

## Конфиденциальность

Keygloss обрабатывает ввод только на этом компьютере и не собирает ни данных об использовании, ни телеметрии. В интернет он выходит только:

- чтобы при запуске проверить на GitHub, нет ли новой версии, и скачать её. Это отключается в разделе «Настройки → Общие» («Проверять обновления при запуске»).
- когда вы нажимаете на ссылку: она открывается в браузере.

Что Keygloss читает, что хранит и как это удалить, описано в [политике конфиденциальности](https://keygloss.com/privacy/) (на английском).

## Поддержать проект

Если Keygloss избавляет вас от перепечатывания, вы можете поддержать его разработку:

- [Boosty](https://boosty.to/xarchange1/donate)
- [Перевод через Т-Банк (подойдёт карта любого банка)](https://t.tb.ru/pm_short/2Jf29Z7cIgW)

## Благодарности

Вдохновлено [Keyboop](https://keyboop.com) ([GitHub](https://github.com/iffuno/keyboop)). Его автор не планирует версии для Windows и Linux, поэтому появился Keygloss.

## Лицензия

MIT, см. [LICENSE](../../LICENSE).
