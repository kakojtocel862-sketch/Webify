package org.webify.template

import android.content.Context
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.widget.Button
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView

/**
 * Экран PIN-блокировки в эстетике Material 3 Expressive (изумрудно-бирюзовая
 * схема Webify). Показывается поверх WebView при запуске и после ухода
 * приложения в фон, если в app_config.json задан pin_code.
 */
class PinLockView(context: Context) : FrameLayout(context) {

    private val input: EditText
    private val error: TextView
    private var expected: String = ""
    private var onUnlocked: (() -> Unit)? = null

    init {
        setBackgroundColor(Color.parseColor("#F4FBF7"))
        isClickable = true
        isFocusable = true
        visibility = View.GONE

        val card = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            setPadding(dp(28), dp(34), dp(28), dp(34))
            background = GradientDrawable().apply {
                shape = GradientDrawable.RECTANGLE
                cornerRadius = dp(32).toFloat()
                setColor(Color.WHITE)
                setStroke(dp(1), Color.parseColor("#D5EAE4"))
            }
            elevation = dp(6).toFloat()
        }
        val cardParams = LayoutParams(
            LayoutParams.MATCH_PARENT,
            LayoutParams.WRAP_CONTENT
        ).apply {
            gravity = Gravity.CENTER
            marginStart = dp(26)
            marginEnd = dp(26)
        }
        addView(card, cardParams)

        card.addView(TextView(context).apply {
            text = "WEBIFY"
            textSize = 13f
            letterSpacing = 0.18f
            setTextColor(Color.parseColor("#006A60"))
            setTypeface(typeface, Typeface.BOLD)
        })

        card.addView(TextView(context).apply {
            text = "Введите PIN-код"
            textSize = 25f
            setTextColor(Color.parseColor("#00382F"))
            setTypeface(typeface, Typeface.BOLD)
            gravity = Gravity.CENTER
            setPadding(0, dp(10), 0, dp(18))
        })

        input = EditText(context).apply {
            inputType = InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_VARIATION_PASSWORD
            imeOptions = EditorInfo.IME_ACTION_DONE
            gravity = Gravity.CENTER
            textSize = 26f
            setTextColor(Color.parseColor("#00382F"))
            setHintTextColor(Color.parseColor("#8AA9A2"))
            hint = "••••"
            isSingleLine = true
            background = GradientDrawable().apply {
                shape = GradientDrawable.RECTANGLE
                cornerRadius = dp(20).toFloat()
                setColor(Color.parseColor("#EEF8F5"))
                setStroke(dp(2), Color.parseColor("#B9DED5"))
            }
            setPadding(dp(18), dp(14), dp(18), dp(14))
            setOnEditorActionListener { _, actionId, _ ->
                if (actionId == EditorInfo.IME_ACTION_DONE) {
                    tryUnlock()
                    true
                } else {
                    false
                }
            }
        }
        card.addView(
            input,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            )
        )

        error = TextView(context).apply {
            text = ""
            textSize = 14f
            setTextColor(Color.parseColor("#B3261E"))
            gravity = Gravity.CENTER
            setPadding(0, dp(10), 0, 0)
            visibility = View.GONE
        }
        card.addView(error)

        val button = Button(context).apply {
            text = "Разблокировать"
            textSize = 16f
            isAllCaps = false
            setTextColor(Color.WHITE)
            stateListAnimator = null
            background = GradientDrawable().apply {
                shape = GradientDrawable.RECTANGLE
                cornerRadius = dp(26).toFloat()
                setColor(Color.parseColor("#006A60"))
            }
            setOnClickListener { tryUnlock() }
        }
        val buttonParams = LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            dp(52)
        ).apply { topMargin = dp(14) }
        card.addView(button, buttonParams)
    }

    fun showFor(pin: String, onUnlocked: () -> Unit) {
        expected = pin
        this.onUnlocked = onUnlocked
        input.setText("")
        error.visibility = View.GONE
        visibility = View.VISIBLE
        input.requestFocus()
        post {
            val imm = context.getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager
            imm.showSoftInput(input, InputMethodManager.SHOW_IMPLICIT)
        }
    }

    fun hideKeyboard() {
        val imm = context.getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager
        imm.hideSoftInputFromWindow(input.windowToken, 0)
    }

    private fun tryUnlock() {
        val value = input.text?.toString()?.trim().orEmpty()
        if (value.isNotEmpty() && value == expected) {
            hideKeyboard()
            visibility = View.GONE
            input.setText("")
            onUnlocked?.invoke()
        } else {
            error.text = "Неверный PIN-код"
            error.visibility = View.VISIBLE
            input.setText("")
            input.requestFocus()
        }
    }

    private fun dp(value: Int): Int =
        (value * resources.displayMetrics.density + 0.5f).toInt()
}
