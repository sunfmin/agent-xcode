import UserNotifications
import {{Name}}Kit
#if os(iOS)
import UIKit
#else
import AppKit
#endif

/// The application's delegate, for what only it is told of notifications: the token Apple's push
/// service handed the device, and the notification the user opened, handed to `push`, which the
/// entry hands the screens (`agent-xcode help push`).
@MainActor
final class PushDelegate: NSObject, UNUserNotificationCenterDelegate {
    let push = PushNotifications(notifier: SystemNotifier())

    /// The token Apple's push service handed this device.
    func registered(_ token: Data) {
        Task { await push.received(DeviceToken(token)) }
    }

    /// A notification arriving while the app is open shows as it would were it closed.
    nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter, willPresent notification: UNNotification
    ) async -> UNNotificationPresentationOptions {
        [.banner, .list, .sound, .badge]
    }

    /// The user opened a notification: the screens show where its `route` leads.
    nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse
    ) async {
        let route = PushRoute(payload: response.notification.request.content.userInfo)
        await MainActor.run { push.route = route }
    }
}

#if os(iOS)
extension PushDelegate: UIApplicationDelegate {
    func application(
        _ application: UIApplication, didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]? = nil
    ) -> Bool {
        UNUserNotificationCenter.current().delegate = self
        return true
    }

    func application(_ application: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken token: Data) {
        registered(token)
    }
}
#else
extension PushDelegate: NSApplicationDelegate {
    func applicationDidFinishLaunching(_ notification: Notification) {
        UNUserNotificationCenter.current().delegate = self
    }

    func application(_ application: NSApplication, didRegisterForRemoteNotificationsWithDeviceToken token: Data) {
        registered(token)
    }
}
#endif

/// The device's notifications: `UNUserNotificationCenter`'s authorization, and the application's
/// registration with Apple's push service.
struct SystemNotifier: Notifier {
    func authorization() async -> PushAuthorization {
        switch await UNUserNotificationCenter.current().notificationSettings().authorizationStatus {
        case .notDetermined: .notDetermined
        case .provisional: .provisional
        case .denied: .denied
        default: .authorized
        }
    }

    func requestAuthorization(provisional: Bool) async throws {
        let options: UNAuthorizationOptions = provisional ? [.alert, .badge, .sound, .provisional] : [.alert, .badge, .sound]
        _ = try await UNUserNotificationCenter.current().requestAuthorization(options: options)
    }

    func registerForRemoteNotifications() {
#if os(iOS)
        UIApplication.shared.registerForRemoteNotifications()
#else
        NSApplication.shared.registerForRemoteNotifications()
#endif
    }
}
