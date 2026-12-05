import AgentXcodeRenderTesting
import Foundation
import Synchronization
import SwiftUI
import Testing
import {{Name}}Kit

#if os(iOS)
@testable import {{Name}}
#else
@testable import {{Name}}Mac
#endif

/// A backend on no network that signs anyone in and deletes any account, keeping the paths and
/// bodies it was sent.
{{#auth-cn}}
/// It texts any code and binds any number; its logins answer the number `bound`, or none.
{{/auth-cn}}
final class FakeAuthBackend: Sendable {
    private let sent = Mutex<[(path: String, body: [String: String])]>([])
{{#auth-cn}}
    private let bound: String?

    init(bound: String? = nil) {
        self.bound = bound
    }
{{/auth-cn}}

    var paths: [String] { sent.withLock { $0.map(\.path) } }
    func body(of path: String) -> [String: String]? { sent.withLock { $0.first { $0.path == path }?.body } }

    var network: Network {
        { request in
            let path = request.url?.path() ?? ""
            let body = (try? JSONDecoder().decode([String: String].self, from: request.httpBody ?? Data())) ?? [:]
            self.sent.withLock { $0.append((path, body)) }
{{#auth-cn}}
            let phone = self.bound.map { #""\#($0)""# } ?? "null"
            let session = #"{"user":"u1","access":"a1","access_expires":1,"refresh":"r1","refresh_expires":2,"phone":\#(phone)}"#
            let answer =
                switch path {
                case "/sms/send": #"{"retry_after":60}"#
                case "/account/phone": #"{"phone":"\#(body["phone"] ?? "")"}"#
                default: path.hasPrefix("/auth/") ? session : "{}"
                }
{{/auth-cn}}
{{^auth-cn}}
            let session = #"{"user":"u1","access":"a1","access_expires":1,"refresh":"r1","refresh_expires":2}"#
            let answer = path.hasPrefix("/auth/") ? session : "{}"
{{/auth-cn}}
            let response = HTTPURLResponse(url: request.url!, statusCode: 200, httpVersion: nil, headerFields: nil)!
            return (Data(answer.utf8), response)
        }
    }
}

/// `screen` in the row's language and, on iOS, its text size.
@MainActor
func shown(_ screen: some View, in row: Case) -> some View {
    #if os(iOS)
    screen.dynamicTypeSize(row.text).environment(\.locale, Locale(identifier: row.language))
    #else
    screen.environment(\.locale, Locale(identifier: row.language))
    #endif
}

/// Each control at least 44 points both ways on iOS; the system's sizes on the Mac.
#if os(iOS)
let minimumControl: CGFloat? = 44
#else
let minimumControl: CGFloat? = nil
#endif

/// The sign-in screen and the deletion's last question across `agent-xcode help render`'s
/// matrix, the counter's rows, on each platform (`agent-xcode help accounts`).
@MainActor
@Suite(.serialized)
struct AuthRenderTests {
    @Test(arguments: Case.all)
    func theSignInScreenOffersEachWayAndSignsInWithoutAnAccount(_ row: Case) async {
        let backend = FakeAuthBackend()
        let account = Account(backend: appBackend, store: MemoryTokenStore(), network: backend.network)
{{#auth-cn}}
        // The ways of an edition that offers an account of the device alone, whichever this is.
        let methods: [SignInMethod] = [.apple, .google, .anonymous]
{{/auth-cn}}
{{^auth-cn}}
        let methods = appSignIn
{{/auth-cn}}
        let anonymous = word(.signInAnonymous, in: row.language)
        let rendered = await render(
            "signin-\(row.name)", size: row.size, style: row.style, into: pictures,
            interact: { screen in
                screen.activate(anonymous)
                await screen.settle(Settle { _ in account.state != .signedOut })
            },
            of: { shown(SignInScreen(account: account, methods: methods), in: row) })

        #expect(account.state == .signedIn(user: "u1", provider: "anonymous"))
        #expect(backend.paths == ["/auth/anonymous"])
        // What `agent-xcode inventory` lists of this screen, and a script finds it by.
        #expect(
            Set(rendered.identifiers) == Set(["signIn.title", "signIn.body"] + methods.map { "signIn.\($0.rawValue)" }),
            "\(rendered.identified)")
        let controls: [String] = methods.compactMap { method -> String? in
            switch method {
{{#auth-cn}}
            case .apple, .phone, .wechat: nil
{{/auth-cn}}
{{^auth-cn}}
            case .apple: nil
{{/auth-cn}}
            case .google: word(.signInGoogle, in: row.language)
            case .anonymous: anonymous
            }
        }
        expectLaidOut(rendered, in: row.size, controls: controls, minimumControl: minimumControl, scrolls: true)
    }

    @Test(arguments: Case.all)
    func theDeletionSaysASubscriptionGoesOnThenAsksAgain(_ row: Case) async {
        let backend = FakeAuthBackend()
        let account = Account(backend: appBackend, store: MemoryTokenStore(), network: backend.network)
        await account.signIn(with: AnonymousProvider())
        account.startDeletion()
        let (forever, cancel) = (word(.deleteForever, in: row.language), word(.cancel, in: row.language))
        let rendered = await render(
            "delete-confirm-\(row.name)", size: row.size, style: row.style, into: pictures,
            interact: { screen in
                screen.activate(word(.deleteContinue, in: row.language))
                await screen.settle(Settle { _ in account.deletion == .confirm })
            },
            of: { shown(AccountScreen(account: account), in: row) })

        #expect(account.deletion == .confirm)
        #expect(rendered.says(word(.deleteConfirm, in: row.language)))
        #expect(backend.paths == ["/auth/anonymous"])
        #expect(
            Set(rendered.identifiers) == ["account.title", "delete.confirm", "delete.forever", "delete.cancel"],
            "\(rendered.identified)")
        expectLaidOut(rendered, in: row.size, controls: [forever, cancel], minimumControl: minimumControl, scrolls: true)
    }
}
