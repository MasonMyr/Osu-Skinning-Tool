# Как выпускать релизы

## Один раз: выложить проект

1. Создайте на GitHub пустой публичный репозиторий `osu-skinning-tool` (без README и лицензии, они уже есть).
2. В папке проекта:

   ```bash
   git init -b main
   git add .
   git status            # target/ в списке быть не должно
   git commit -m "First public version"
   git remote add origin https://github.com/MasonMyr/osu-skinning-tool.git
   git push -u origin main
   ```

3. Сайт: **Settings → Pages → Deploy from a branch → `main`, папка `/docs`**. Через пару минут он откроется на <https://masonmyr.github.io/osu-skinning-tool/>.

Если назовёте репозиторий иначе, замените адрес в `README.md`, `README.ru.md`, `RELEASING.md`, `Cargo.toml` и `docs/index.html`.

## Каждый релиз

1. Поднимите версию в `Cargo.toml` (`version = "0.2.0"`) и соберите проект, чтобы обновился `Cargo.lock`:

   ```bash
   cargo test
   cargo build --release
   ```

   Какую цифру менять: `0.1.1` — исправления, `0.2.0` — новые возможности, `1.0.0` — когда считаете программу законченной.

2. Запустите `target/release/osu-skin-editor.exe` и пройдитесь по главному: создать скин, вставить картинку, сохранить, открыть «Просмотр», экспортировать `.osk`.

3. Закоммитьте и поставьте тег. Тег — это версия с буквой `v`:

   ```bash
   git add Cargo.toml Cargo.lock
   git commit -m "Release 0.2.0"
   git tag v0.2.0
   git push origin main v0.2.0
   ```

4. Дальше работает GitHub: вкладка **Actions** → **Release**. Он проверит, что тег совпадает с версией, прогонит тесты, соберёт `.exe` и создаст релиз со списком изменений.

5. Откройте релиз и допишите сверху пару строк для людей: что нового и зачем обновляться. Кнопка «Скачать» на сайте всегда ведёт на последний релиз, её менять не нужно.

## Если что-то пошло не так

**Сборка упала.** Исправьте, закоммитьте и переставьте тег (можно, пока релиз не опубликован):

```bash
git tag -d v0.2.0
git push origin :refs/tags/v0.2.0
git tag v0.2.0
git push origin main v0.2.0
```

**В опубликованном релизе нашли баг.** Не подменяйте файл, выпустите `0.2.1`.

**Нужно без автосборки.** Соберите сами и загрузите:

```bash
cargo build --release
cp target/release/osu-skin-editor.exe osu-skinning-tool.exe
gh release create v0.2.0 osu-skinning-tool.exe --title "OST v0.2.0" --generate-notes
```

То же самое через сайт: **Releases → Draft a new release**, выберите тег и перетащите `.exe`.

## Полезно знать

- SmartScreen ругается на неподписанные `.exe`. Бесплатную подпись для открытых проектов даёт [SignPath Foundation](https://signpath.org).
- Стандартные картинки внутри `.exe` частично под CC BY-NC, поэтому продавать программу или прятать её за оплату нельзя.
