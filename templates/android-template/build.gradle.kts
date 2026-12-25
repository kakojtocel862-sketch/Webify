// Корневой build-скрипт шаблона Android-раннера Webify.
// Шаблон собирается в base_template.apk, который webify-core затем
// перепаковывает под конкретное приложение (ассеты, конфиг, иконки, подпись).
plugins {
    id("com.android.application") version "8.7.3" apply false
    id("org.jetbrains.kotlin.android") version "2.0.21" apply false
}
