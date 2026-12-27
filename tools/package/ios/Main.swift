// Blitfin's page inside an iOS app (docs/decisions/0083): the files `web/build.sh` makes,
// out of the app's own folder, in the system's WKWebView. Everything on the screen is the
// page's. What is here is what a browser would have done for it, or does differently:
//
// - the files, handed out under a name of their own, `.wasm` as what it is;
// - a finger drawn in from the left edge, which is the page's `escape`: an iPhone has no
//   other way back;
// - the display kept on while something plays (page.js, the one the app for Android has),
//   and the screen turned on its side for what plays, on an iPhone: the page asks for
//   both through `blitfinApp`.
import UIKit
import WebKit

/// The scheme the files go by, and the name: nothing is asked for over a network. A page
/// under a scheme of the app's own counts as safe, and may still ask a server at home
/// over plain http, which a page under https may not.
private let scheme = "blitfin"
private let home = "\(scheme)://localhost/"

/// The colour the page has behind everything (`theme::GROUND`), for what is around it.
private let ground = UIColor(red: 0x0b / 255, green: 0x0b / 255, blue: 0x0d / 255, alpha: 1)

@main
final class App: UIResponder, UIApplicationDelegate {
    func application(
        _ application: UIApplication,
        didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]? = nil
    ) -> Bool {
        // What the page keeps includes the token the server gave: not into a backup.
        if var kept = FileManager.default.urls(for: .libraryDirectory, in: .userDomainMask).first?
            .appendingPathComponent("WebKit", isDirectory: true)
        {
            try? FileManager.default.createDirectory(at: kept, withIntermediateDirectories: true)
            var values = URLResourceValues()
            values.isExcludedFromBackup = true
            try? kept.setResourceValues(values)
        }
        return true
    }

    func application(
        _ application: UIApplication,
        configurationForConnecting session: UISceneSession,
        options: UIScene.ConnectionOptions
    ) -> UISceneConfiguration {
        let scene = UISceneConfiguration(name: nil, sessionRole: session.role)
        scene.delegateClass = Scene.self
        return scene
    }
}

final class Scene: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?

    func scene(
        _ scene: UIScene,
        willConnectTo session: UISceneSession,
        options: UIScene.ConnectionOptions
    ) {
        guard let scene = scene as? UIWindowScene else { return }
        let window = UIWindow(windowScene: scene)
        window.backgroundColor = ground
        window.rootViewController = Page()
        window.makeKeyAndVisible()
        self.window = window
    }
}

final class Page: UIViewController, WKURLSchemeHandler, WKScriptMessageHandler,
    WKNavigationDelegate
{
    private var web: WKWebView!
    /// Where the page's files are, inside the app.
    private let files = Bundle.main.bundleURL.appendingPathComponent("web", isDirectory: true)

    /// The page asked for the screen on its side (`blitfinApp.turn`): while it is, on
    /// its side is the only way the screen stands, however the iPhone is held and
    /// whether or not it is kept from turning.
    private var turned = false
    /// When the page's process ended of late.
    private var ended: [Date] = []

    override var preferredStatusBarStyle: UIStatusBarStyle { .lightContent }
    override var prefersHomeIndicatorAutoHidden: Bool { true }
    override var supportedInterfaceOrientations: UIInterfaceOrientationMask {
        turned ? .landscape : super.supportedInterfaceOrientations
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = ground

        let configuration = WKWebViewConfiguration()
        configuration.setURLSchemeHandler(self, forURLScheme: scheme)
        // The picture plays in the page, under the page's own controls, and what somebody
        // picked plays without a second touch.
        configuration.allowsInlineMediaPlayback = true
        configuration.mediaTypesRequiringUserActionForPlayback = []
        // `blitfinApp` as the page knows it, before the page starts, and what stands in
        // for the browser's hold on the display.
        // An iPad is turned by whoever holds it, and beside another app not at all.
        let turns = UIDevice.current.userInterfaceIdiom == .phone
        var additions = """
            window.blitfinApp = {
              awake: (on) => webkit.messageHandlers.blitfin.postMessage({ awake: !!on }),
              leave: () => {},
              turns: () => \(turns),
              turn: (wide) => webkit.messageHandlers.blitfin.postMessage({ turn: !!wide }),
            };
            """
        if let more = Bundle.main.url(forResource: "page", withExtension: "js"),
            let text = try? String(contentsOf: more, encoding: .utf8)
        {
            additions += "\n" + text
        }
        #if targetEnvironment(simulator)
            additions += "\n" + Trial.additions
        #endif
        configuration.userContentController.add(self, name: "blitfin")
        configuration.userContentController.addUserScript(
            WKUserScript(source: additions, injectionTime: .atDocumentStart, forMainFrameOnly: true))

        web = WKWebView(frame: .zero, configuration: configuration)
        web.navigationDelegate = self
        web.isOpaque = false
        web.backgroundColor = ground
        web.scrollView.backgroundColor = ground
        // The page is as big as its view and scrolls nothing itself.
        web.scrollView.bounces = false
        web.scrollView.contentInsetAdjustmentBehavior = .never
        #if targetEnvironment(simulator)
            if #available(iOS 16.4, *) { web.isInspectable = true }
        #endif

        // Inside what the screen's corners, its notch and the bar to go home leave: the
        // page knows of none of them.
        web.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(web)
        let safe = view.safeAreaLayoutGuide
        NSLayoutConstraint.activate([
            web.topAnchor.constraint(equalTo: safe.topAnchor),
            web.bottomAnchor.constraint(equalTo: safe.bottomAnchor),
            web.leadingAnchor.constraint(equalTo: safe.leadingAnchor),
            web.trailingAnchor.constraint(equalTo: safe.trailingAnchor),
        ])

        let back = UIScreenEdgePanGestureRecognizer(target: self, action: #selector(goBack))
        back.edges = .left
        view.addGestureRecognizer(back)

        #if targetEnvironment(simulator)
            Trial.listen(to: web)
        #endif
        load()
    }

    /// Shows the page from its beginning.
    private func load() {
        var address = home + "index.html"
        #if targetEnvironment(simulator)
            address += Trial.query
        #endif
        if let address = URL(string: address) {
            web.load(URLRequest(url: address))
        }
    }

    /// Back, as the page takes it from a keyboard.
    @objc private func goBack(_ swipe: UIScreenEdgePanGestureRecognizer) {
        guard swipe.state == .ended else { return }
        web.evaluateJavaScript(
            """
            (() => {
              const to = document.querySelector("textarea") ?? document.body;
              for (const kind of ["keydown", "keyup"]) {
                to.dispatchEvent(new KeyboardEvent(kind, { key: "Escape", code: "Escape", bubbles: true, cancelable: true }));
              }
            })()
            """)
    }

    // The files of the page.

    func webView(_ webView: WKWebView, start task: WKURLSchemeTask) {
        guard let asked = task.request.url else {
            return task.didFailWithError(URLError(.badURL))
        }
        let path = asked.path.isEmpty || asked.path == "/" ? "/index.html" : asked.path
        let file = files.appendingPathComponent(String(path.dropFirst())).standardizedFileURL
        // Nothing from outside the page's folder, whatever the address says.
        guard file.path.hasPrefix(files.standardizedFileURL.path + "/"),
            let data = try? Data(contentsOf: file, options: .mappedIfSafe),
            let answer = HTTPURLResponse(
                url: asked, statusCode: 200, httpVersion: "HTTP/1.1",
                headerFields: ["Content-Type": kind(path), "Content-Length": String(data.count)])
        else {
            return task.didFailWithError(URLError(.fileDoesNotExist))
        }
        task.didReceive(answer)
        task.didReceive(data)
        task.didFinish()
    }

    func webView(_ webView: WKWebView, stop task: WKURLSchemeTask) {}

    /// A browser starts the program as it arrives only where it is called what it is.
    private func kind(_ path: String) -> String {
        switch (path as NSString).pathExtension {
        case "html": return "text/html; charset=utf-8"
        case "js": return "text/javascript; charset=utf-8"
        case "wasm": return "application/wasm"
        case "png": return "image/png"
        case "svg": return "image/svg+xml"
        default: return "application/octet-stream"
        }
    }

    /// Nothing else is shown in the page's place.
    func webView(
        _ webView: WKWebView,
        decidePolicyFor action: WKNavigationAction,
        decisionHandler: @escaping (WKNavigationActionPolicy) -> Void
    ) {
        decisionHandler(action.request.url?.scheme == scheme ? .allow : .cancel)
    }

    /// iOS ends the page's process when it is short of memory, mostly while the app is
    /// not in front, and the system's engine failing ends it too (seen in the simulator
    /// as the page's program was set up, three times in a row and not a fourth). Its
    /// place would stay empty: the page starts again, and what it had asked of the app
    /// is let go. One that ended five times within a minute is left alone.
    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        UIApplication.shared.isIdleTimerDisabled = false
        turn(false)
        ended = ended.filter { $0.timeIntervalSinceNow > -60 } + [Date()]
        if ended.count <= 5 { load() }
    }

    /// Stands the screen on its side for what plays, or lets it stand as it is held.
    private func turn(_ wide: Bool) {
        guard wide != turned else { return }
        turned = wide
        // On its side is then the only way it may stand, and it goes there by itself.
        setNeedsUpdateOfSupportedInterfaceOrientations()
        // Back, it would stay as it is, a way it may still stand: upright is asked
        // for, and whoever holds it otherwise turns it from there.
        if !wide {
            view.window?.windowScene?.requestGeometryUpdate(
                .iOS(interfaceOrientations: .portrait))
        }
    }

    // What the page asks of the app.

    func userContentController(
        _ controller: WKUserContentController,
        didReceive message: WKScriptMessage
    ) {
        guard let said = message.body as? [String: Any] else { return }
        if let awake = said["awake"] as? Bool {
            UIApplication.shared.isIdleTimerDisabled = awake
        }
        if let wide = said["turn"] as? Bool { turn(wide) }
        #if targetEnvironment(simulator)
            if let line = said["log"] as? String { Trial.note(line) }
            if said["awake"] != nil {
                Trial.note("display kept on: \(UIApplication.shared.isIdleTimerDisabled)")
            }
            if let wide = said["wide"] as? Bool {
                view.window?.windowScene?.requestGeometryUpdate(
                    .iOS(interfaceOrientations: wide ? .landscapeRight : .portrait))
            }
        #endif
    }
}

#if targetEnvironment(simulator)
    /// For trying the app in Xcode's simulator, which can be started, looked at and
    /// stopped from a command line but not touched from one. In the simulator only, and
    /// in no app for a device: what `ask.js` in the app's folder for passing things says
    /// is run in the page, and what it answers is written beside it, as `answer.txt`.
    /// `BLITFIN_QUERY` in the environment goes after the page's address, what the page
    /// complains of is kept in `page.log`, and `blitfinTrial.wide(true)` there turns the
    /// device on its side, which no command does.
    enum Trial {
        private static let folder = FileManager.default.temporaryDirectory

        static var query: String {
            ProcessInfo.processInfo.environment["BLITFIN_QUERY"].map { "?" + $0 } ?? ""
        }

        static let additions = """
            (() => {
              const tell = (line) => webkit.messageHandlers.blitfin.postMessage({ log: String(line) });
              const error = console.error.bind(console);
              console.error = (...said) => { tell(said.join(" ")); error(...said); };
              addEventListener("error", (event) => tell(event.message));
              addEventListener("unhandledrejection", (event) => tell(event.reason));
              window.blitfinTrial = {
                wide: (on) => webkit.messageHandlers.blitfin.postMessage({ wide: !!on }),
              };
            })();
            """

        static func note(_ line: String) {
            let log = folder.appendingPathComponent("page.log")
            let data = Data((line + "\n").utf8)
            if let file = try? FileHandle(forWritingTo: log) {
                file.seekToEndOfFile()
                file.write(data)
                try? file.close()
            } else {
                try? data.write(to: log)
            }
        }

        static func listen(to web: WKWebView) {
            let ask = folder.appendingPathComponent("ask.js")
            let answer = folder.appendingPathComponent("answer.txt")
            Timer.scheduledTimer(withTimeInterval: 0.2, repeats: true) { [weak web] _ in
                guard let web, let script = try? String(contentsOf: ask, encoding: .utf8) else {
                    return
                }
                try? FileManager.default.removeItem(at: ask)
                // The body of a function, which may wait: what it returns is the answer.
                web.callAsyncJavaScript(script, arguments: [:], in: nil, in: .page) { result in
                    let text: String
                    switch result {
                    case .success(let value): text = String(describing: value)
                    case .failure(let error): text = "error: \(error)"
                    }
                    try? text.write(to: answer, atomically: true, encoding: .utf8)
                }
            }
        }
    }
#endif
