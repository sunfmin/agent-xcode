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

/// A backend on no network for the phone number: it texts any code, signs in with any, binds any,
/// keeping the paths and bodies it was sent. Its logins answer `phone` bound or not.
final class FakePhoneBackend: Sendable {
    private let sent = Mutex<[(path: String, body: [String: String])]>([])
    private let bound: String?

    init(bound: String?) {
        self.bound = bound
    }

    var paths: [String] { sent.withLock { $0.map(\.path) } }
    func body(of path: String) -> [String: String]? { sent.withLock { $0.first { $0.path == path }?.body } }

    var network: Network {
        { request in
            let path = request.url?.path() ?? ""
            let body = (try? JSONDecoder().decode([String: String].self, from: request.httpBody ?? Data())) ?? [:]
            self.sent.withLock { $0.append((path, body)) }
            let phone = self.bound.map { #""\#($0)""# } ?? "null"
            let answer =
                switch path {
                case "/sms/send": #"{"retry_after":60}"#
                case "/account/phone": #"{"phone":"\#(body["phone"] ?? "")"}"#
                default: #"{"user":"u1","access":"a1","access_expires":1,"refresh":"r1","refresh_expires":2,"phone":\#(phone)}"#
                }
            let response = HTTPURLResponse(url: request.url!, statusCode: 200, httpVersion: nil, headerFields: nil)!
            return (Data(answer.utf8), response)
        }
    }
}

/// WeChat installed, as a test has it, signing in with a code.
struct InstalledWeChat: WeChatLogin {
    let name = "wechat"
    var isInstalled: Bool { true }
    func credential() async throws -> AuthCredential { AuthCredential(provider: name, fields: ["code": "wx-code"]) }
    func handle(_ url: URL) -> Bool { false }
    func handle(_ activity: NSUserActivity) -> Bool { false }
}

/// A number and a code, typed as the user would.
let typedNumber = "13800000000"
let typedCode = "123456"

/// The China edition's sign-in (a phone number and its code, WeChat where installed, Sign in with
/// Apple) and the binding of a phone number, across `agent-xcode help render`'s matrix, the
/// counter's rows, on each platform (`agent-xcode help accounts`).
@MainActor
@Suite(.serialized)
struct AuthCnRenderTests {
    @Test(arguments: Case.all)
    func thePhoneNumberSignsInWithTheCodeTextedToIt(_ row: Case) async {
        let backend = FakePhoneBackend(bound: typedNumber)
        let account = Account(backend: appBackend, store: MemoryTokenStore(), network: backend.network, requiresPhone: true)
        let rendered = await render(
            "signin-phone-\(row.name)", size: row.size, style: row.style, into: pictures,
            interact: { screen in
                screen.type(typedNumber, into: "signIn.phone")
                await screen.settle()
                screen.activate(word(.phoneSendCode, in: row.language))
                await screen.settle(Settle { _ in backend.paths.contains("/sms/send") })
                screen.type(typedCode, into: "signIn.code")
                await screen.settle()
                screen.activate(word(.phoneSignIn, in: row.language))
                await screen.settle(Settle { _ in account.state != .signedOut })
            },
            of: { shown(SignInScreen(account: account, methods: [.phone, .wechat, .apple], wechat: nil), in: row) })

        #expect(account.state == .signedIn(user: "u1", provider: "phone"))
        #expect(backend.paths == ["/sms/send", "/auth/phone"])
        #expect(backend.body(of: "/auth/phone") == ["command": "auth", "verb": "phone", "phone": typedNumber, "code": typedCode])
        // The wait before another code, counted down on the button that sent it.
        let waits = (50...60).map { word(.phoneResendIn($0), in: row.language) }
        #expect(rendered.words.contains { waits.contains($0) }, "\(rendered.words)")
        #expect(
            Set(rendered.identifiers)
                == ["signIn.title", "signIn.body", "signIn.phone", "signIn.send", "signIn.code", "signIn.confirm", "signIn.apple"],
            "\(rendered.identified)")
        expectLaidOut(
            rendered, in: row.size, controls: [word(.phoneSignIn, in: row.language)], minimumControl: minimumControl,
            scrolls: true)
    }

    @Test(arguments: Case.all)
    func anAccountWithoutItsPhoneNumberBindsOneBeforeAnythingElse(_ row: Case) async {
        let backend = FakePhoneBackend(bound: nil)
        let account = Account(backend: appBackend, store: MemoryTokenStore(), network: backend.network, requiresPhone: true)
        await account.signIn(with: InstalledWeChat())
        #expect(account.state == .mustBindPhone(user: "u1", provider: "wechat"))
        let rendered = await render(
            "bind-phone-\(row.name)", size: row.size, style: row.style, into: pictures,
            interact: { screen in
                screen.type(typedNumber, into: "bindPhone.phone")
                await screen.settle()
                screen.activate(word(.phoneSendCode, in: row.language))
                await screen.settle(Settle { _ in backend.paths.contains("/sms/send") })
                screen.type(typedCode, into: "bindPhone.code")
                await screen.settle()
                screen.activate(word(.bindPhone, in: row.language))
                await screen.settle(Settle { _ in !account.state.needsPhone })
            },
            of: { shown(BindPhoneScreen(account: account), in: row) })

        #expect(account.state == .signedIn(user: "u1", provider: "wechat"))
        #expect(backend.paths == ["/auth/wechat", "/sms/send", "/account/phone"])
        #expect(backend.body(of: "/account/phone") == ["command": "account", "verb": "phone", "phone": typedNumber, "code": typedCode])
        #expect(
            Set(rendered.identifiers)
                == [
                    "bindPhone.title", "bindPhone.body", "bindPhone.phone", "bindPhone.send", "bindPhone.code",
                    "bindPhone.confirm", "bindPhone.signOut",
                ],
            "\(rendered.identified)")
        expectLaidOut(
            rendered, in: row.size, controls: [word(.bindPhone, in: row.language), word(.signOut, in: row.language)],
            minimumControl: minimumControl, scrolls: true)
    }

    @Test(arguments: Case.all)
    func withoutWeChatInstalledTheSignInScreenOffersNone(_ row: Case) async {
        let account = Account(backend: appBackend, store: MemoryTokenStore(), network: FakePhoneBackend(bound: nil).network)
        // This edition's WeChat, if it links one, asked of the device: no simulator and no test
        // Mac has WeChat installed.
        #expect(appWeChat?.isInstalled != true)
        let rendered = await render(
            "signin-no-wechat-\(row.name)", size: row.size, style: row.style, into: pictures,
            of: { shown(SignInScreen(account: account, methods: [.phone, .wechat, .apple], wechat: appWeChat), in: row) })
        let installed = await render(
            "signin-wechat-\(row.name)", size: row.size, style: row.style, into: pictures,
            of: { shown(SignInScreen(account: account, methods: [.phone, .wechat, .apple], wechat: InstalledWeChat()), in: row) })

        #expect(rendered.identifiers.contains("signIn.wechat") == false, "\(rendered.identified)")
        #expect(rendered.says(word(.signInWeChat, in: row.language)) == false)
        #expect(installed.identifiers.contains("signIn.wechat"), "\(installed.identified)")
        expectLaidOut(installed, in: row.size, controls: [word(.signInWeChat, in: row.language)], minimumControl: minimumControl, scrolls: true)
    }
}
