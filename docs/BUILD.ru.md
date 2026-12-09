# Сборка и проверки

[English](BUILD.md) | Русский

Исходники предназначены для Windows x64. Публичный бинарник собран Rust 1.99.1
для `x86_64-pc-windows-gnu`; Node 24.19.0 / npm 12.0.2. Версии зависимостей
зафиксированы в Cargo.lock и package-lock.json. Байт-в-байт воспроизводимость не заявляется.

## Стандартная среда Windows

Для нового рабочего места: Rust/rustup, Node.js 24.19.0, Microsoft C++ Build Tools
с Desktop development with C++, Windows SDK и WebView2 Runtime. Это обычные
[требования Tauri для Windows](https://v2.tauri.app/start/prerequisites/#windows).
`rust-toolchain.toml` фиксирует Rust 1.99.1. Рекомендуемый путь разработчика —
MSVC x64. Первый [GitHub CI](https://github.com/vaulthunt3r/BlackoutNet/actions/runs/48135709191)
на `windows-2022` прошёл 8 декабря, включая сборку MSVC. Это программные проверки,
а не подтверждение совместимости Wi-Fi-оборудования.

```powershell
npm ci
npx playwright install chromium
npm test
cargo test --locked --lib --bin blackoutnet
./scripts/build.ps1 -Package
./scripts/build-installer.ps1
```

Команды выполняются из корня репозитория в PowerShell 7. `build.ps1` использует
инструменты из PATH и не требует частной установки компилятора. Для GNU можно
указать `-Target x86_64-pc-windows-gnu`; сначала установите этот target и MinGW-w64.
Нативная часть Windows-only. Linux/macOS сборка здесь не поддержана.

`npm test` строит frontend и запускает Playwright. По умолчанию используется
Chromium, установленный Playwright. `BLACKOUTNET_TEST_BROWSER` задаёт явный путь
к браузеру; локальный `.tools/playwright` используется только при наличии.

## Пакеты

`build.ps1 -Package` создаёт portable ZIP и каталог приложения в `dist`.
`build-installer.ps1` загружает NSIS и Microsoft WebView2 по закреплённым URL и
SHA-256 из `installer/dependencies.json`, проверяет подпись Microsoft и создаёт
Setup. Первый запуск требует сети; WebView2-пакет имеет большой размер.

MSVC может статически связывать WebView2 loader; GNU-сборке требуется соседний
`WebView2Loader.dll`. Упаковка включает DLL, если она присутствует в папке бинарника.
Состав пакета задан явно. Приватные настройки и отчёты туда не копируются.
LICENSE проекта и notices третьих сторон должны оставаться в дистрибутиве.

Обновление pin WebView2 требует проверки источника, хеша и подписи, а не только
замены числа. Пакеты не подписываются сертификатом проекта в этой beta.

## Границы проверок

- Rust library/desktop и Playwright используют преимущественно искусственные
  входные состояния. Они не создают реальную точку доступа.
- `cargo test --locked` дополнительно собирает read-only Windows diagnostics
  в игнорируемый `checks/windows-diagnostics`. Этот файл может содержать личные данные.
- `scripts/check-packaging.ps1` — локальная QA-проверка установки, обновления,
  portable и удаления. Нужны оба установщика (обычный и `-QA`), уже установленный
  WebView2 и предыдущий unpacked 0.4.24 в `dist/BlackoutNet-0.4.24` либо явно заданный
  `-PreviousDistributionRoot`. Она создаёт тестовые ярлыки и запись удаления Windows.
- `scripts/check-public-tree.mjs` проверяет публичный набор файлов. Он не заменяет
  ручную проверку сообщений, скриншотов и архивов.
- Настройка `.github/workflows/checks.yml` выполняет software checks и сборку,
  имеет только read-доступ к репозиторию и не публикует релизы автоматически.
  Первый запуск прошёл; для последующих изменений нужны отдельные результаты проверок.

Аппаратная матрица и непроверенные сценарии: [COMPATIBILITY.md](COMPATIBILITY.ru.md).
