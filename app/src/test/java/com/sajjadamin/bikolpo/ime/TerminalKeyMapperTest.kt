package com.sajjadamin.bikolpo.ime

import android.view.KeyEvent
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class TerminalKeyMapperTest {

    @Test
    fun mapsLettersBracketsAndControlSymbolsCleanly() {
        assertEquals(KeyEvent.KEYCODE_C, TerminalKeyMapper.resolveCtrlKeyCode('c'))
        assertEquals(KeyEvent.KEYCODE_C, TerminalKeyMapper.resolveCtrlKeyCode('C'))
        assertEquals(KeyEvent.KEYCODE_D, TerminalKeyMapper.resolveCtrlKeyCode('d'))
        assertEquals(KeyEvent.KEYCODE_Z, TerminalKeyMapper.resolveCtrlKeyCode('z'))
        assertEquals(KeyEvent.KEYCODE_L, TerminalKeyMapper.resolveCtrlKeyCode('l'))
        assertEquals(KeyEvent.KEYCODE_LEFT_BRACKET, TerminalKeyMapper.resolveCtrlKeyCode('['))
        assertEquals(KeyEvent.KEYCODE_BACKSLASH, TerminalKeyMapper.resolveCtrlKeyCode('\\'))
        assertEquals(KeyEvent.KEYCODE_RIGHT_BRACKET, TerminalKeyMapper.resolveCtrlKeyCode(']'))
        assertEquals(KeyEvent.KEYCODE_SPACE, TerminalKeyMapper.resolveCtrlKeyCode(' '))
        assertNull(TerminalKeyMapper.resolveCtrlKeyCode('অ'))

        val (down, up) = TerminalKeyMapper.buildCtrlKeyEventSpecs(KeyEvent.KEYCODE_C)
        assertEquals(KeyEvent.ACTION_DOWN, down.action)
        assertEquals(KeyEvent.ACTION_UP, up.action)
        assertEquals(KeyEvent.KEYCODE_C, down.keyCode)
        assertEquals(KeyEvent.KEYCODE_C, up.keyCode)
        assertEquals(TerminalKeyMapper.CTRL_META_STATE, down.metaState)
        assertEquals(TerminalKeyMapper.CTRL_META_STATE, up.metaState)
    }

    @Test
    fun mapsDirectEscapeTabAndArrowKeys() {
        assertEquals(KeyEvent.KEYCODE_ESCAPE, TerminalDirectKey.ESC.keyCode)
        assertEquals(KeyEvent.KEYCODE_TAB, TerminalDirectKey.TAB.keyCode)
        assertEquals(KeyEvent.KEYCODE_DPAD_LEFT, TerminalDirectKey.LEFT.keyCode)
        assertEquals(KeyEvent.KEYCODE_DPAD_DOWN, TerminalDirectKey.DOWN.keyCode)
        assertEquals(KeyEvent.KEYCODE_DPAD_UP, TerminalDirectKey.UP.keyCode)
        assertEquals(KeyEvent.KEYCODE_DPAD_RIGHT, TerminalDirectKey.RIGHT.keyCode)

        val (down, up) = TerminalKeyMapper.buildDirectKeyEventSpecs(TerminalDirectKey.ESC)
        assertEquals(KeyEvent.ACTION_DOWN, down.action)
        assertEquals(KeyEvent.ACTION_UP, up.action)
        assertEquals(KeyEvent.KEYCODE_ESCAPE, down.keyCode)
        assertEquals(KeyEvent.KEYCODE_ESCAPE, up.keyCode)
        assertEquals(0, down.metaState)
        assertEquals(0, up.metaState)
    }
}
