package com.sajjadamin.bikolpo.ime

import android.view.KeyEvent

enum class TerminalDirectKey(val keyCode: Int) {
    ESC(KeyEvent.KEYCODE_ESCAPE),
    TAB(KeyEvent.KEYCODE_TAB),
    LEFT(KeyEvent.KEYCODE_DPAD_LEFT),
    DOWN(KeyEvent.KEYCODE_DPAD_DOWN),
    UP(KeyEvent.KEYCODE_DPAD_UP),
    RIGHT(KeyEvent.KEYCODE_DPAD_RIGHT)
}

data class MappedKeySpec(
    val action: Int,
    val keyCode: Int,
    val metaState: Int
) {
    fun toKeyEvent(eventTimeMs: Long): KeyEvent = KeyEvent(
        eventTimeMs,
        eventTimeMs,
        action,
        keyCode,
        0,
        metaState
    )
}

object TerminalKeyMapper {

    const val CTRL_META_STATE: Int = KeyEvent.META_CTRL_ON or KeyEvent.META_CTRL_LEFT_ON

    fun resolveCtrlKeyCode(ch: Char): Int? {
        val lower = ch.lowercaseChar()
        if (lower in 'a'..'z') {
            return KeyEvent.KEYCODE_A + (lower - 'a')
        }
        return when (ch) {
            '[' -> KeyEvent.KEYCODE_LEFT_BRACKET
            '\\' -> KeyEvent.KEYCODE_BACKSLASH
            ']' -> KeyEvent.KEYCODE_RIGHT_BRACKET
            '^', '6' -> KeyEvent.KEYCODE_6
            '_', '-' -> KeyEvent.KEYCODE_MINUS
            '/' -> KeyEvent.KEYCODE_SLASH
            ' ' -> KeyEvent.KEYCODE_SPACE
            '2' -> KeyEvent.KEYCODE_2
            '3' -> KeyEvent.KEYCODE_3
            '4' -> KeyEvent.KEYCODE_4
            '5' -> KeyEvent.KEYCODE_5
            '7' -> KeyEvent.KEYCODE_7
            '8' -> KeyEvent.KEYCODE_8
            else -> null
        }
    }

    fun buildCtrlKeyEventSpecs(keyCode: Int): Pair<MappedKeySpec, MappedKeySpec> {
        return MappedKeySpec(KeyEvent.ACTION_DOWN, keyCode, CTRL_META_STATE) to
            MappedKeySpec(KeyEvent.ACTION_UP, keyCode, CTRL_META_STATE)
    }

    fun buildDirectKeyEventSpecs(key: TerminalDirectKey): Pair<MappedKeySpec, MappedKeySpec> {
        return MappedKeySpec(KeyEvent.ACTION_DOWN, key.keyCode, 0) to
            MappedKeySpec(KeyEvent.ACTION_UP, key.keyCode, 0)
    }

    fun createCtrlKeyEventPair(
        keyCode: Int,
        eventTimeMs: Long
    ): Pair<KeyEvent, KeyEvent> {
        val (downSpec, upSpec) = buildCtrlKeyEventSpecs(keyCode)
        return downSpec.toKeyEvent(eventTimeMs) to upSpec.toKeyEvent(eventTimeMs)
    }

    fun createDirectKeyEventPair(
        key: TerminalDirectKey,
        eventTimeMs: Long
    ): Pair<KeyEvent, KeyEvent> {
        val (downSpec, upSpec) = buildDirectKeyEventSpecs(key)
        return downSpec.toKeyEvent(eventTimeMs) to upSpec.toKeyEvent(eventTimeMs)
    }
}
