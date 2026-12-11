package ai.eigna.bots

import ai.eigna.bots.core.SecondBrainState
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SecondBrainTest {
    @Test
    fun telegramHistoryScanGateRequiresStandardPairingFirst() {
        assertFalse(SecondBrainState.canStartTelegramHistoryScan(false))
        assertTrue(SecondBrainState.canStartTelegramHistoryScan(true))
        assertTrue(SecondBrainState.TELEGRAM_GATE_MESSAGE.contains("standard pairing"))
    }

    @Test
    fun secondBrainTasksDedupeAndToggle() {
        val brain = SecondBrainState()
            .addTask("Send Series A memo to Elena")
            .addTask("send series a memo to elena")
        assertEquals(1, brain.tasks.size)
        assertFalse(brain.tasks[0].done)

        val toggled = brain.toggleTask(brain.tasks[0].id)
        assertTrue(toggled.tasks[0].done)
    }
}
