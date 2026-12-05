# J.A.R.V.I.S — Rust (egui), без Electron

## Сборка на Windows
1. Установите Rust: https://rustup.rs (установщик сам предложит поставить
   «Visual Studio Build Tools» — согласитесь, нужен компонент «Разработка классических приложений на C++»).
2. Дважды щёлкните `build.bat` → получите `JARVIS.exe` рядом с `build.bat`.
   (или вручную: `cargo build --release`, файл будет в `target\release\jarvis.exe`)

## Без установки Rust
Загрузите папку на GitHub — `.github/workflows/build.yml` соберёт exe сам
(вкладка Actions → артефакт JARVIS).

## Свой логотип
Положите `logo.png` рядом с `JARVIS.exe` (лучше на чёрном фоне — чёрный станет прозрачным).

## Что внутри
- `src/glass.rs` — родное стекло Windows 11 (Acrylic через DWM), без задержки при перетаскивании
- `src/main.rs` — заставка, HUD-кольца, панели, консоль, кнопки окна
- запасное стекло из обоев при развороте/потере фокуса и повторное включение acrylic после выхода из полного экрана

Требуется Windows 11 22H2+ для acrylic (на Windows 10 фон будет просто тёмным).
