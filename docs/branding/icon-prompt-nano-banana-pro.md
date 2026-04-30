# Промпт для иконки приложения (Nano Banana Pro / Gemini 3 Pro Image)

Используйте текст ниже как **основной промпт** в Nano Banana Pro. При необходимости добавьте негативные ужесточения: без мелкого текста, без фотореалистичного лица, без шумного фона.

## Технические требования к результату (для постобработки)

| Параметр | Значение |
|----------|----------|
| Формат экспорта | **PNG** |
| Размер | **1024×1024 px** (строго квадрат) |
| Цветовое пространство | sRGB |
| Фон | **Прозрачный** или очень сплошной однотонный (если прозрачность недоступна — однотонный тёмно-синий или почти чёрный без градиента по краю) |
| Безопасная зона | Главный символ и контраст **вписывать в центральные ~80%** кадра; по краям оставить «воздух» — иначе обрезка при генерации `.ico` даст плохую читаемость |
| Детализация | Иконка должна читаться в **32×32** и **16×16** на панели задач; избегать тонких линий толщиной < 4 px на масштабе 1024 |

После генерации выровняйте холст до квадрата, при необходимости увеличьте контраст, затем прогоните через `npm run tauri icon <файл.png>`.

---

## Промпт (скопировать целиком)

```
Design a single app icon for a desktop product named "ExoTikA": a personal offline-first AI companion chat application (privacy-minded, local SQLite memory, dark UI).

Style: modern flat vector emblem with subtle depth, not a photograph, not 3D neon gamer style. Premium software branding, suitable for Windows/macOS dock.

Motif: abstract symbol suggesting conversation, memory, or a calm neural companion — for example a softened speech bubble merged with a minimal gem or orbit, or layered rounded shapes suggesting recall and dialogue. No literal robot face, no stock "AI brain" clipart.

Color: deep blue and violet accent on dark navy base, one small electric cyan or soft amber highlight for focus. High contrast for small sizes.

Composition: perfectly centered, square canvas, generous margin, icon mark only — no wordmark, no letters spelling the name, no watermark, no UI chrome, no window frame.

Output: clean edges, crisp shapes, no thin hairlines, no textured noise background, no lens flare, no photorealistic materials.
Aspect ratio 1:1. App icon sheet, master asset 1024x1024.
```

## Вариант на русском (если модель лучше понимает RU)

```
Иконка приложения для десктопа «ExoTikA» — локальный ИИ-компаньон с чатом и памятью (SQLite), тёмный интерфейс, упор на приватность.

Стиль: современная плоская векторная эмблема с лёгким объёмом, не фото, не игровой неон. Вид премиального настольного софта.

Образ: абстрактный знак диалога и памяти — например округлый пузырь речи с минималистичным «ядром» или орбитой. Без робота, без человеческого лица, без клише «мозг ИИ».

Цвета: тёмно-синий фон знака, акценты фиолетовый и циан или мягкий янтарь, высокий контраст для мелкого размера.

Квадрат 1:1, центрировано, поля по краям. Без текста и букв на иконке, без водяных знаков, без рамки окна.

1024×1024, чёткие края, без шумного фона и без тонких ниточных линий.
```

## Примечание про водяные знаки

Изображения, созданные в продуктах Google для Nano Banana Pro, могут содержать невидимую метку SynthID. Для иконки с открытой лицензией это обычно допустимо; если нужен полностью «чистый» ассет, доведите контур в векторном редакторе или сгенерируйте в инструменте без такой политики.
