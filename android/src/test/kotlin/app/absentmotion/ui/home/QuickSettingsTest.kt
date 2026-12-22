package app.absentmotion.ui.home

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class QuickSettingsTest {
    @Test fun nothingSavedShowsTheDefaultsWithTheTheme() {
        assertEquals(QuickDefault, quickSettings(null))
        assertTrue("theme" in quickSettings(null))
    }

    @Test fun savedOrderIsKeptBehindTheAppCard() {
        assertEquals(listOf("app", "font", "language", "theme"), quickSettings(listOf("font", " language", "unknown", "theme", "font")))
        assertEquals(listOf("app"), quickSettings(listOf("")))
    }

    @Test fun theAppCardCannotBeRemovedOrMoved() {
        assertEquals(QuickDefault, quickSettings(QuickDefault - "app"))
        assertEquals(listOf("app", "language", "theme"), quickSettings(listOf("language", "app", "theme")))
        val shown = QuickDefault - "app"
        assertEquals(listOf("app", "language") + (shown - "language"), quickSettings(movedToolOrder(shown, shown.indexOf("language"), 0)))
    }

    @Test fun addAndRemoveStillWork() {
        assertEquals(QuickDefault + "font", quickSettings(QuickDefault + "font"))
        assertEquals(QuickDefault - "language", quickSettings(QuickDefault - "language"))
    }
}
