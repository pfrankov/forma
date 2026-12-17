import AppKit

// The menu has the same lifetime as the private loopback server. Closing
// the input pipe also takes the child down if the app is killed abruptly.
final class Controller: NSObject, NSApplicationDelegate {
    private let server = Process()
    private let input = Pipe()
    private let output = Pipe()
    private var item: NSStatusItem!
    private var stopping = false
    private var ready = false
    private let location = URL(string: "http://127.0.0.1:4764/")!

    func applicationDidFinishLaunching(_ notification: Notification) {
        item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
        item.button?.image = NSImage(systemSymbolName: "waveform",accessibilityDescription: "Форма")
        item.button?.toolTip = "Форма"
        let menu = NSMenu()
        for (name, action, key) in [
            ("Открыть Форму", #selector(openPlayer), "o"),
            ("Скопировать адрес", #selector(copyURL), "c"),
            ("Завершить Форму", #selector(quit), "q")
        ] {
            if key == "q" { menu.addItem(.separator()) }
            let row = menu.addItem(withTitle: name, action: action, keyEquivalent: key)
            row.target = self
        }
        item.menu = menu
        guard let url = Bundle.main.url(forAuxiliaryExecutable: "forma-server") else {
            fail("В приложении отсутствует сервер.")
            return
        }
        server.executableURL = url
        server.arguments = ["--parent-pipe"]
        server.standardInput = input
        server.standardOutput = output
        server.terminationHandler = { [weak self] _ in
            DispatchQueue.main.async { [weak self] in
                guard let self, !self.stopping else { return }
                self.fail(self.ready ? "Сервер остановился. Откройте приложение снова." :
                    "Не удалось запустить сервер на порту 4764. Проверьте, не занял ли порт другой процесс.")
            }
        }
        output.fileHandleForReading.readabilityHandler = { [weak self] handle in
            let message = handle.availableData
            handle.readabilityHandler = nil
            DispatchQueue.main.async { [weak self] in
                guard let self, message == Data((self.location.absoluteString + "\n").utf8) else { return }
                self.ready = true
                if !CommandLine.arguments.contains("--background") { self.openPlayer() }
            }
        }
        do { try server.run() }
        catch { fail(error.localizedDescription) }
    }
    private func fail(_ reason: String) {
        let alert = NSAlert()
        alert.messageText = "Форма"
        alert.informativeText = reason
        NSApp.activate(ignoringOtherApps:true)
        alert.runModal()
        quit()
    }
    @objc func copyURL() {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(location.absoluteString, forType: .string)
    }
    @objc func openPlayer() {
        if ready { NSWorkspace.shared.open(location) }
    }
    @objc func quit() { NSApp.terminate(nil) }
    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows: Bool) -> Bool {
        openPlayer()
        return false
    }
    func applicationWillTerminate(_ notification: Notification) {
        stopping = true
        try? input.fileHandleForWriting.close()
    }
}
let app = NSApplication.shared
let controller = Controller()
app.delegate = controller
app.run()
