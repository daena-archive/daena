// Run the layout fixtures at desktop window width, without opening a project.
import Cocoa
import WebKit

class ResultHandler: NSObject, WKScriptMessageHandler {
    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
        if message.name == "timeline" {
            view.setFrameSize(NSSize(width: CGFloat(message.body as! Int), height: 869))
            return
        }
        let result = message.body as! String
        print(result)
        exit(result == "Split layout checks passed" ? 0 : 1)
    }
}

let app = NSApplication.shared
let config = WKWebViewConfiguration()
config.websiteDataStore = .nonPersistent()
// macOS can throttle the offscreen fixture while another window is in front.
if #available(macOS 14.0, *) {
    config.preferences.inactiveSchedulingPolicy = .none
}
config.userContentController.add(ResultHandler(), name: "result")
config.userContentController.add(ResultHandler(), name: "timeline")
let view = WKWebView(frame: NSRect(x: 0, y: 0, width: 1440, height: 869), configuration: config)
let host = NSWindow(contentRect: view.frame, styleMask: .borderless, backing: .buffered, defer: false)
host.contentView = view
host.ignoresMouseEvents = true
host.setFrameOrigin(NSPoint(x: 0, y: 0))
host.orderBack(nil)
let file = URL(fileURLWithPath: CommandLine.arguments[1])
view.loadHTMLString(try String(contentsOf: file, encoding: .utf8), baseURL: URL(string: "https://fixture.invalid/"))
DispatchQueue.main.asyncAfter(deadline: .now() + 210) {
    print("Split layout checks timed out")
    exit(1)
}
app.run()
