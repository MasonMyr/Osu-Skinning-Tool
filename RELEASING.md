# Как выпускать релизы

## Один раз: открыть проект

Репозиторий уже создан: <https://github.com/MasonMyr/Osu-Skinning-Tool>, пока он закрытый.

1. Закоммитьте последние правки и отправьте их:

   ```bash
   git add -A
   git status            # target/ в списке быть не должно
   git commit -m "First public version"
   git push -u origin main
   ```

2. Выпустите первую версию, пока никто не смотрит: так сборка проверится до открытия, а кнопка «Скачать» сразу заработает.

   ```bash
   git tag v0.1.0
   git push origin v0.1.0
   ```

   Вкладка **Actions** должна стать зелёной, а в **Releases** появиться `osu-skinning-tool.exe`. Скачайте его и запустите.

3. Откройте репозиторий: **Settings → General → Danger Zone → Change visibility → Public**.

4. Включите сайт: **Settings → Pages → Deploy from a branch → `main`, папка `/docs`**. Через пару минут он откроется на <https://masonmyr.github.io/Osu-Skinning-Tool/>.

Если переименуете репозиторий, замените адрес в `README.md`, `README.ru.md`, `RELEASING.md`, `Cargo.toml` и `docs/index.html`.

## Каждый релиз

1. Поднимите версию в `Cargo.toml` (`version = "0.2.0"`) и соберите проект, чтобы обновился `Cargo.lock`:

   ```bash
   cargo test
   cargo build --release
   ```

   Какую цифру менять: `0.1.1` — исправления, `0.2.0` — новые возможности, `1.0.0` — когда считаете программу законченной.

   Та же версия написана в `README.md`, `README.ru.md` и в `docs/index.html` (шаг «Скачайте» на двух языках и подвал): поправьте и там. В приложении она меняется сама. Найти все места: `grep -rn "0\.1\.0" README* docs/index.html`.

2. Запустите `target/release/osu-skin-editor.exe` и пройдитесь по главному: создать скин, вставить картинку, сохранить, открыть «Просмотр», экспортировать `.osk`.

3. Закоммитьте и поставьте тег. Тег — это версия с буквой `v`:

   ```bash
   git add Cargo.toml Cargo.lock README.md README.ru.md docs/index.html
   git commit -m "Release 0.2.0"
   git tag v0.2.0
   git push origin main v0.2.0
   ```

4. Дальше работает GitHub: вкладка **Actions** → **Release**. Он проверит, что тег совпадает с версией, прогонит тесты, соберёт `.exe` и создаст релиз со списком изменений.

5. Откройте релиз и допишите сверху пару строк для людей: что нового и зачем обновляться. Кнопка «Скачать» на сайте всегда ведёт на последний релиз, её менять не нужно.

## Если что-то пошло не так

**Сборка упала.** Исправьте, закоммитьте и переставьте тег. Если релиз уже успел создаться, но его ещё никто не скачал, сначала удалите его: `gh release delete v0.2.0 --yes`.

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
