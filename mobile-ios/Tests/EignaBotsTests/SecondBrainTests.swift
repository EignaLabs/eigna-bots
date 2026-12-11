import XCTest
@testable import EignaBots

final class SecondBrainTests: XCTestCase {
    func testTelegramHistoryScanGateRequiresStandardPairingFirst() {
        XCTAssertFalse(SecondBrainState.canStartTelegramHistoryScan(telegramPaired: false))
        XCTAssertTrue(SecondBrainState.canStartTelegramHistoryScan(telegramPaired: true))
        XCTAssertTrue(SecondBrainState.telegramGateMessage.contains("standard pairing"))
    }

    func testSecondBrainTaskAddDedupeAndToggle() {
        var brain = SecondBrainState()
        brain.addTask(title: "Send Series A memo to Elena")
        brain.addTask(title: "send series a memo to elena")
        XCTAssertEqual(brain.tasks.count, 1)
        XCTAssertFalse(brain.tasks[0].done)

        let taskId = brain.tasks[0].id
        brain.toggleTask(id: taskId)
        XCTAssertTrue(brain.tasks[0].done)
    }
}
